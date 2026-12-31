# Login (Microsoft → Minecraft) – hand-over notes

No tokens, passwords or personal account data in this file.

## How it works

```
system browser → authorization code (PKCE S256, random state) → Microsoft tokens
→ Xbox Live → XSTS → Minecraft token → profile (+ entitlements if no profile) → save account
```

- Client ID: `crates/dbl-auth/src/config.rs` (`CLIENT_ID`, the only place). `consumers` endpoint, no client secret, redirect `http://localhost:<free port>/`.
- The local listener binds `127.0.0.1` and, if possible, `[::1]` on the same port **before** the browser opens. It accepts only `GET /`, ignores a wrong or missing `state`, and closes after success, cancel, error or 5 minutes.
- Device code login is the fallback ("Sign in with a code"). It shares `AuthClient::chain_from_ms` with the browser login and the refresh.
- Tokens:
  - In the OS keychain (`de.darkbot.launcher`, key `<account id>:msa-refresh` / `:mc-access`).
  - Long values are split into parts of 1000 characters with a generation number, so an interrupted save never mixes old and new parts.
  - Without a keychain, tokens live in memory only ("signed in until the launcher closes"). Never in a file.
- `accounts.json` (format 2, migrates format 1): internal ID, UUID, name, skin, cape, status `ready`/`needs_login`, active account. Atomic write; a damaged file is kept as `accounts.json.damaged-<time>`.
- Central session function: `AccountService::session(account_id)`.
  - Uses a token that is still valid for at least 5 minutes.
  - Otherwise it refreshes and saves a new refresh token **before** calling Xbox.
  - One lock per account.
  - `invalid_grant` → `needs_login`, but the account stays.
  - Network, 429 and 5xx never sign anybody out.
- Game launch:
  - `AccountService::resolve_launch_account(instance.account)`: the instance's own account first, then the active one.
  - `launch_session(id, allow_offline)` offers offline only for accounts verified before, and only after a real outage.
  - `launch::LaunchAuth` fills `${auth_*}`, `${user_type}`, `${user_properties}`, `${clientid}` and `${auth_session}`.
  - `TokenMasker` removes the exact token from everything that is shown or logged.

## Important files

| File | What |
|---|---|
| `crates/dbl-auth/src/config.rs` | Client ID, scopes, redirect, endpoints |
| `crates/dbl-auth/src/error.rs` | `AuthError` with stable codes (`ALL_CODES`), retry flag, safe details |
| `crates/dbl-auth/src/http.rs` | Retries (3×, jitter), `Retry-After`, size limit, clock check |
| `crates/dbl-auth/src/{microsoft,xbox,minecraft}.rs` | The individual steps |
| `crates/dbl-auth/src/flow.rs` | `AuthClient`, shared chain, steps for the UI |
| `crates/dbl-auth/src/loopback.rs` | Local redirect listener |
| `crates/dbl-auth/src/store.rs` | Keychain / memory and moving between them, splitting long tokens |
| `crates/dbl-auth/src/service.rs` | Accounts, session function, offline, instance account |
| `crates/dbl-auth/src/launch.rs` | Launch placeholders, token masking, installation ID |
| `apps/launcher/src-tauri/src/accounts.rs` | Tauri commands and events |
| `apps/launcher/src-tauri/src/keychain.rs` | The keychain, shared with the DarkBot account; logs why it is missing |
| `apps/launcher/src/stores/auth.ts`, `components/LoginDialog.tsx`, `components/AccountMenu.tsx` | UI |

## Commands and events (Tauri)

- **Commands:** `accounts_list`, `account_login_browser`, `account_login_device`, `account_login_cancel(attemptId)`, `account_login_open_browser(attemptId)`, `account_open_help(page)`, `account_refresh(accountId)`, `account_set_active(accountId)`, `account_remove(accountId)`.
- **Events:** `auth-progress {attemptId, step}`, `auth-url`, `auth-browser-failed`, `auth-finished {attemptId, account}`, `auth-failed {attemptId, code, retryable, detail}`, `accounts-changed`.
- The UI ignores events of other attempts.

## Tests

```bash
CARGO_BUILD_JOBS=2 cargo test -p dbl-auth --all-features      # unit + mock-server tests, no internet
cargo test -p dbl-auth --test online -- --ignored              # real Microsoft check (device code, nothing is signed in)
cd apps/launcher && pnpm test                                  # UI, including texts for every error code
```

## Decisions

- Login requests use the User-Agent `DarkbotLauncher/<version>` without contact. Other APIs use `DarkbotLauncher/<version> (dark-bot.eu)`.
- No automatic redirects on token requests.
- The UUID is passed to the game without dashes.
- An Xbox `2148916262` is retried once with fresh Xbox tokens, but with the same Microsoft access token: it was just issued, so a new one would not help.
- **Retries:**
  - Microsoft token requests (code, refresh, device code) are repeated **only** if they provably never left (connection error). After a timeout or 5xx the code or refresh token may already be redeemed or rotated; repeating it would cause `invalid_grant`.
  - Xbox and Minecraft calls are repeated up to 3× for connection errors, timeouts and 5xx.
- **Keychain unavailable at start** (locked, Secret Service missing): memory mode. A missing token then yields `KEYCHAIN_UNAVAILABLE`, never `needs_login`.
  - "Try again" in the account menu or on the DarkBot page probes once more (`TokenStore::recheck`). If the keychain works then, everything saved or deleted in memory since the start moves there first, for all accounts. After that the launcher stays with it.
  - It never probes again by itself: that can open an unlock dialog.
  - On Linux every probe opens a new connection to the Secret Service. `keyring` alone connects only once per run and remembers a failure, hence the two direct dependencies on its parts.
  - The expiry of a Minecraft token that is only in memory stays there too. In `accounts.json` it would vouch for an older token from the keychain after the next start.
- **Removing an account** always works. If the keychain is broken or unavailable, `accounts.json` keeps the internal ID under `removed`, and the tokens are deleted as soon as the keychain works again. So no entries are left orphaned.
- After `GAME_NOT_OWNED` / `PROFILE_MISSING` during a refresh, `last_verified_at` is cleared, so there is no offline start any more.
- Test endpoints exist only with the `test-endpoints` feature (enabled for the crate's own tests). The app has no way to use them.
- 403 counts as `APP_NOT_APPROVED` only with the "Invalid app registration" message.

## Open points

- **Azure** (done on 29.12.2026):
  - Redirect URI `http://localhost` under "Mobile and desktop applications".
  - Public client flows enabled (the real device-code check now passes).
  - Display name fixed.
- **Mojang approval** (`aka.ms/mce-reviewappid`): requested on 29.12.2026, granted on 31.12.2026. Not proven with a real sign-in yet. Without it, `login_with_xbox` answers 403 → `APP_NOT_APPROVED`.
- **Keychain persistence across a real app restart** is not proven yet; the VM has no Secret Service. Test on Windows, macOS and Linux desktops.
- **DarkBot account:** separate from the Minecraft accounts, see [KONTO.md](KONTO.md). It shares the keychain and the HTTP rules of this crate. The Minecraft token never goes to a DarkBot server.

## Extensions

- E1 (skin & cape): OFF.
