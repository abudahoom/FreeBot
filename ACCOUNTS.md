# FreeBot account hosting

Guest mode works without a server. The desktop client uses Supabase Auth for email and phone OTP and the Supabase Data API for text chat copies. A FreeBot login does not authorize any AI provider.

## Deployment

1. Create a dedicated Supabase project in an approved region and apply [account.sql](account.sql) through the SQL editor. Run it as one transaction. Check that row level security is enabled. Use two independent test accounts to check that each can insert and update its own chat and cannot read, overwrite or delete the other's chat. Confirm anonymous requests have no access.
2. Enable email signup and set the Confirm signup and Magic Link templates to display **{{ .Token }}**. Connect a production SMTP sender and check email delivery to a controlled address. See [email OTP](https://supabase.com/docs/guides/auth/auth-email-passwordless).
3. For phone signup enable Phone Auth and configure [an SMS provider](https://supabase.com/docs/guides/auth/phone-login) in Supabase. Set delivery rate limits, geographic restrictions and a spending cap with the sender before opening access. Verify the flow with test numbers. Email and phone can create separate accounts.
4. Set the following public build variables in the build environment or GitHub repository variables. Rebuild with npm run installer. Use the 20-character project reference as FREEBOT_SUPABASE_REF, the sb_publishable_ key as FREEBOT_PUBLISHABLE_KEY, FREEBOT_EMAIL_OTP=1 after verifying email delivery and FREEBOT_SMS=1 only after testing the SMS sender. Keep all private admin, SMTP and SMS secrets on the service. Never put them in build variables.
5. Sign in on PC A, create a text thread, receive a reply and confirm the cloud status. On PC B sign in with the same contact, open Saved chats, refresh and restore the chat. Check guest history, private threads and chats with files stay out. Try a wrong and an expired code. Check the remote list after deleting a cloud copy.

## What gets saved

The native process holds the session in memory. Quitting requires another code. Hiding to tray keeps it signed in. Only new standard chats and copies opened from Saved chats in that session are eligible for automatic backup. The latest 200 cloud copies appear in the list. Opening one starts a separate local thread with its own cloud ID for future replies. Each upload replaces the previous snapshot of that thread. There is no background merge or offline queue. Another successful reply or rename retries a failed save while signed in.

Cloud storage includes titles, message text, roles, model names and timestamps. Chat content can be read by database administrators. A credential check can block uploads but cannot detect every secret. Chats over the upload limit, private threads and threads containing private messages or attached files stay local. Enabling Private or deleting a local thread does not erase an earlier upload. Remove it in Saved chats. Signing out disconnects the account. Local history and AI connections remain available to this Windows user.

ChatGPT opens the installed Codex CLI login in the browser. The provider switch controls plan use. OpenCode supports limited keyless access. Ollama uses installed local models. Claude and Gemini API routes still require their own credentials.
