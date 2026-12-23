# FreeBot account preview

The [Windows release](https://github.com/abudahoom/FreeBot/releases/latest) remains at 0.4.0. The [preview source](https://github.com/abudahoom/FreeBot/tree/freebot-account-preview) includes optional account sign-in, chat backups, provider filters, the media library and an installer.

## What works

Guest history stays in the Windows profile. The preview includes browser sign-in through an installed Codex CLI, keyless OpenCode access subject to provider capacity and local Ollama support. AI provider access remains separate from FreeBot sign-in.

The hosted chat table is protected by row-level security. A transaction with synthetic authenticated identities confirmed that the owner could insert and update a chat. The second identity could see, update and delete zero rows. The transaction was rolled back. A separate native test confirmed the live API denied a guest read. All 40 offline native tests and 18 frontend tests passed. The sign-in UI tests used simulated responses.

## Before public release

Email and SMS sign-in are unavailable. A custom SMTP sender and two numeric email templates are needed for email codes. Phone authentication needs an SMS provider. Real code delivery, cross-device restore and clean Windows installation still need acceptance testing.

Only new eligible text chats created during a signed-in session are backed up. Restoring a chat creates a separate local copy. A prior upload remains until deleted from Saved chats. Local copies remain available to the Windows profile after sign-out. The database administrator can read uploaded text. See the [account guide](https://github.com/abudahoom/FreeBot/blob/freebot-account-preview/ACCOUNTS.md) for details.
