use super::{entry, Provider, Settings};
use crate::providers::vault;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{Client, Response};
use serde_json::{json, Value};
use std::{io::Cursor, time::Duration};

const LIMIT: usize = 10 * 1024 * 1024;
const RESPONSE_MAX: usize = LIMIT * 4 / 3 + 8192;
const COMFY: &str = "http://127.0.0.1:8188";
const FLUX: &str = "@cf/black-forest-labs/flux-1-schnell";

fn client() -> Result<Client, String> {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| "Could not initialize the image connection.".into())
}
async fn body(mut response: Response, max: usize) -> Result<Vec<u8>, String> {
    if response.content_length().is_some_and(|n| n > max as u64) {
        return Err("Image response was too large.".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Image response ended early.")?
    {
        if chunk.len() > max.saturating_sub(bytes.len()) {
            return Err("Image response was too large.".into());
        }
        bytes.extend_from_slice(&chunk)
    }
    Ok(bytes)
}
fn status(code: u16, cloudflare: bool) -> Result<(), String> {
    match code{
        200..=299=>Ok(()),
        429 if cloudflare=>Err("Cloudflare is at its limit or busy. No retry or paid fallback was sent. Check your Workers AI usage, wait, or explicitly choose Local ComfyUI.".into()),
        429=>Err("This image provider is rate-limited. No other provider was contacted.".into()),
        401|403=>Err("The image provider rejected access. Check the credential and account plan.".into()),
        _=>Err(format!("The image provider declined the request (HTTP {code})."))
    }
}
async fn json_result(response: Response, max: usize) -> Result<Value, String> {
    status(response.status().as_u16(), false)?;
    serde_json::from_slice(&body(response, max).await?)
        .map_err(|_| "Invalid response from the image provider.".into())
}
fn decode(value: &Value) -> Result<Vec<u8>, String> {
    let text = value.as_str().ok_or("The provider returned no image.")?;
    if text.len() > RESPONSE_MAX {
        return Err("Image response was too large.".into());
    }
    STANDARD
        .decode(text)
        .map_err(|_| "Invalid encoded image.".into())
}
pub fn png(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() > LIMIT {
        return Err("Image exceeded 10 MiB.".into());
    }
    let reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| "Invalid image.")?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
    ) {
        return Err("The provider did not return a supported raster image.".into());
    }
    let mut reader = reader;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(40 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| "Unreadable or oversized image.")?;
    let mut result = Cursor::new(Vec::new());
    image
        .write_to(&mut result, image::ImageFormat::Png)
        .map_err(|_| "Could not store the image.")?;
    let result = result.into_inner();
    if result.len() > LIMIT {
        return Err("Image exceeded 10 MiB.".into());
    }
    Ok(result)
}
async fn cloud(http: &Client, p: Provider, s: &Settings, prompt: &str) -> Result<Vec<u8>, String> {
    let key = vault::read(&entry(p)?)?.ok_or("Add your own image API credential in Settings.")?;
    let request=match p {
        Provider::Cloudflare=>http.post(format!("https://api.cloudflare.com/client/v4/accounts/{}/ai/run/{FLUX}",s.cloudflare_account))
            .bearer_auth(key.as_str()).json(&json!({"prompt":prompt,"steps":4})),
        Provider::Openai=>http.post("https://api.openai.com/v1/images/generations")
            .bearer_auth(key.as_str()).json(&json!({"model":"gpt-image-2.6-flare","prompt":prompt,"n":1,"size":"1024x1024","quality":"low","output_format":"png"})),
        Provider::Gemini=>http.post("https://generativelanguage.googleapis.com/v1beta/interactions")
            .header("x-goog-api-key",crate::providers::gemini::header(key.as_str())?)
            .header("Api-Revision","2026-05-20")
            .json(&json!({"model":"gemini-nano-banana-3","store":false,"input":prompt,
                 "response_format":{"type":"image","aspect_ratio":"1:1","image_size":"1K","mime_type":"image/png"}})),
        Provider::Comfy=>return Err("Invalid cloud provider.".into())
    };
    let response = request
        .send()
        .await
        .map_err(|_| "Could not reach the image provider.")?;
    status(response.status().as_u16(), p == Provider::Cloudflare)?;
    if response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("image/"))
    {
        return body(response, LIMIT).await;
    }
    let value: Value = json_result(response, RESPONSE_MAX).await?;
    let image = match p {
        Provider::Cloudflare => value.pointer("/result/image"),
        Provider::Openai => value.pointer("/data/0/b64_json"),
        Provider::Gemini => value["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|step| step["type"] == "model_output")
            .flat_map(|step| step["content"].as_array().into_iter().flatten())
            .find(|part| part["type"] == "image")
            .and_then(|part| part.get("data")),
        Provider::Comfy => None,
    }
    .ok_or("The requested image was unavailable.")?;
    decode(image)
}
pub async fn checkpoints() -> Result<Vec<String>, String> {
    checkpoint_list(&client()?, COMFY).await
}
async fn checkpoint_list(http: &Client, base: &str) -> Result<Vec<String>, String> {
    let response = http
        .get(format!("{base}/object_info/CheckpointLoaderSimple"))
        .send()
        .await
        .map_err(|_| "Start ComfyUI on this PC at 127.0.0.1:8188.")?;
    let value = json_result(response, 512 * 1024).await?;
    let all = value
        .pointer("/CheckpointLoaderSimple/input/required/ckpt_name/0")
        .and_then(Value::as_array)
        .ok_or("ComfyUI did not list any checkpoints.")?;
    Ok(all
        .iter()
        .filter_map(Value::as_str)
        .filter(|s| s.len() < 256 && !s.chars().any(char::is_control))
        .take(120)
        .map(str::to_owned)
        .collect())
}
fn comfy_graph(checkpoint: &str, prompt: &str, seed: i64) -> Value {
    json!({
        "1":{"class_type":"CheckpointLoaderSimple","inputs":{"ckpt_name":checkpoint}},
        "2":{"class_type":"CLIPTextEncode","inputs":{"clip":["1",1],"text":prompt}},
        "3":{"class_type":"CLIPTextEncode","inputs":{"clip":["1",1],"text":""}},
        "4":{"class_type":"EmptyLatentImage","inputs":{"width":512,"height":512,"batch_size":1}},
        "5":{"class_type":"KSampler","inputs":{"model":["1",0],"positive":["2",0],"negative":["3",0],"latent_image":["4",0],"seed":seed,"steps":20,"cfg":7,"sampler_name":"euler","scheduler":"normal","denoise":1}},
        "6":{"class_type":"VAEDecode","inputs":{"samples":["5",0],"vae":["1",2]}},
        "7":{"class_type":"PreviewImage","inputs":{"images":["6",0]}}
    })
}
pub(super) async fn comfy(
    http: &Client,
    s: &Settings,
    prompt: &str,
    base: &str,
) -> Result<Vec<u8>, String> {
    if !checkpoint_list(http, base).await?.contains(&s.checkpoint) {
        return Err("Select an installed Stable Diffusion checkpoint in Settings.".into());
    }
    let graph = comfy_graph(
        &s.checkpoint,
        prompt,
        crate::db::now().rem_euclid(i64::from(u32::MAX)),
    );
    let response = http
        .post(format!("{base}/prompt"))
        .json(&json!({"prompt":graph}))
        .send()
        .await
        .map_err(|_| "Could not queue the local image.")?;
    let queued = json_result(response, 128 * 1024).await?;
    let id = queued["prompt_id"]
        .as_str()
        .filter(|id| {
            id.len() <= 50
                && !id.is_empty()
                && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        .ok_or("ComfyUI did not accept the image job.")?;
    loop {
        tokio::time::sleep(Duration::from_millis(900)).await;
        let res = http
            .get(format!("{base}/history/{id}"))
            .send()
            .await
            .map_err(|_| "Lost the connection to ComfyUI.")?;
        let history = json_result(res, 256 * 1024).await?;
        let Some(item) = history.get(id) else {
            continue;
        };
        let image = item
            .pointer("/outputs/7/images/0")
            .ok_or("ComfyUI finished without an image. Check your checkpoint.")?;
        let filename = image["filename"]
            .as_str()
            .filter(|n| !n.is_empty() && n.len() < 128 && !n.contains(['\\', '/', ':']))
            .ok_or("Unexpected image name.")?;
        if image["type"] != "temp" || image["subfolder"].as_str() != Some("") {
            return Err("Unexpected ComfyUI image location.".into());
        }
        let response = http
            .get(format!("{base}/view"))
            .query(&[("filename", filename), ("type", "temp")])
            .send()
            .await
            .map_err(|_| "Could not retrieve the local image.")?;
        status(response.status().as_u16(), false)?;
        return body(response, LIMIT).await;
    }
}
pub async fn run(provider: Provider, settings: &Settings, prompt: &str) -> Result<Vec<u8>, String> {
    let http = client()?;
    let raw = if provider == Provider::Comfy {
        comfy(&http, settings, prompt, COMFY).await?
    } else {
        cloud(&http, provider, settings, prompt).await?
    };
    png(&raw)
}
#[test]
fn rejects_web_content_and_free_exhaustion_has_no_fallback() {
    assert!(png(b"<svg><script>alert(1)</script></svg>").is_err());
    assert!(status(429, true)
        .unwrap_err()
        .contains("No retry or paid fallback"));
    let graph = comfy_graph("local.safetensors", "a local image", 1);
    assert_eq!(graph["7"]["class_type"], "PreviewImage");
}
