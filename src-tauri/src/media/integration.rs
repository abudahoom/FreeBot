use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

fn read_request(sock: &mut TcpStream) -> (String, Vec<u8>) {
    let mut r = BufReader::new(sock);
    let mut line = String::new();
    r.read_line(&mut line).unwrap();
    let path = line.split_whitespace().nth(1).unwrap().to_owned();
    let mut length = 0;
    loop {
        line.clear();
        r.read_line(&mut line).unwrap();
        if line.trim().is_empty() {
            break;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
    }
    let mut data = vec![0; length];
    r.read_exact(&mut data).unwrap();
    (path, data)
}
#[tokio::test]
async fn local_generation_returns_raster_to_thread_and_library() {
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    server.set_nonblocking(true).unwrap();
    let addr = server.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        for _ in 0..4 {
            let start = std::time::Instant::now();
            let mut socket = loop {
                match server.accept() {
                    Ok((s, _)) => break s,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(8) =>
                    {
                        std::thread::sleep(Duration::from_millis(12))
                    }
                    Err(e) => panic!("fixture connection: {e}"),
                }
            };
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let (path, data) = read_request(&mut socket);
            let (type_, body) = if path.starts_with("/view?") {
                assert!(path.contains("type=temp"));
                let mut out = std::io::Cursor::new(vec![]);
                ::image::DynamicImage::new_rgb8(24, 24)
                    .write_to(&mut out, ::image::ImageFormat::Png)
                    .unwrap();
                ("image/png", out.into_inner())
            } else {
                let value = match path.as_str() {
                    "/object_info/CheckpointLoaderSimple" => {
                        json!({"CheckpointLoaderSimple":{"input":{"required":{"ckpt_name":[["local.safetensors"]]}}}})
                    }
                    "/prompt" => {
                        let sent: Value = serde_json::from_slice(&data).unwrap();
                        assert_eq!(sent["prompt"]["2"]["inputs"]["text"], "Make a sword icon");
                        assert_eq!(sent["prompt"]["7"]["class_type"], "PreviewImage");
                        assert_eq!(sent["prompt"].as_object().unwrap().len(), 7);
                        json!({"prompt_id":"job-1"})
                    }
                    "/history/job-1" => {
                        json!({"job-1":{"outputs":{"7":{"images":[{"filename":"preview.png","type":"temp","subfolder":""}]}}}})
                    }
                    _ => panic!("Unexpected route"),
                };
                ("application/json", value.to_string().into_bytes())
            };
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: {type_}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
            socket.write_all(&body).unwrap();
        }
    });
    let settings = Settings {
        checkpoint: "local.safetensors".into(),
        ..Default::default()
    };
    let result = tokio::time::timeout(
        Duration::from_secs(10),
        image::comfy(
            &reqwest::Client::new(),
            &settings,
            "Make a sword icon",
            &format!("http://{addr}"),
        ),
    )
    .await
    .unwrap()
    .unwrap();
    worker.join().unwrap();
    let normalized = image::png(&result).unwrap();
    let c = db::open(std::path::Path::new(":memory:")).unwrap();
    let id = insert(
        &c,
        1,
        Provider::Comfy,
        "Make a sword icon",
        &normalized,
        true,
    )
    .unwrap();
    let thread = list(&c, Some(1), "", "image", 0).unwrap();
    let library = list(&c, None, "sword", "image", 0).unwrap();
    assert_eq!(thread, library);
    assert_eq!(thread[0]["id"], id);
    assert_eq!(read(&c, id).unwrap().2, normalized);
}
