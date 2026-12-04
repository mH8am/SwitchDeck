# SwitchDeck

Save several accounts and switch between them in one click. Works with the Riot Client on macOS and Windows.

> SwitchDeck is an independent project. It is not made, endorsed or supported by Riot Games. Game names are trademarks of their owners. The game logos in the app are Riot Games' artwork, used only to label games; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

![SwitchDeck: your accounts, with ranks, bans and decay countdown](docs/screenshot.png)

<p>
  <img src="docs/screenshot-switching.png" alt="Switching accounts: progress screen" width="49%" />
  <img src="docs/screenshot-settings.png" alt="Settings: language, PIN lock, encrypted backup" width="49%" />
</p>

*The pictures use sample accounts.*

## What it does
- One click: signs out, signs in to the account you pick, and starts the game you choose. When you add an account you tick the games it plays (Valorant, League of Legends, TFT, Runeterra), and it gets a square button for each, so the same account can play whichever you feel like today.
- Comes to the front when you sign out of the Riot Client.
- Switch from the tray menu without opening the window.
- LoL and TFT ranks, ban warnings, a League rank decay countdown, and when you last played each account.
- Notes per account, and sorting by your own order, last played, rank or name.
- Passwords are kept in macOS Keychain or Windows Credential Manager, never in a plain file.
- Encrypted backup file to move your accounts to another computer.
- Optional PIN lock, with auto-lock when you're away and "Forgot PIN?" through your computer's login.
- In English, French, Spanish, Portuguese (Brazil), Turkish and Korean.
- Updates itself.

## Install
Download the installer for your system from this repository's **Releases** page.

**macOS** (`.dmg`): drag SwitchDeck to Applications. The app is not notarized by Apple, so the first time macOS blocks it: open **System Settings → Privacy & Security** and press **Open Anyway**. When asked about your keychain, enter your Mac password and choose **Always Allow**.

**Windows** (`-setup.exe` or `.msi`): if SmartScreen appears, press **More info → Run anyway**. Windows support is new and has had little testing.

You need the Riot Client installed.

## First use
1. Press **+ Add account** and enter a name, Riot username and password, then tick the games this account plays and pick its main game.
2. Select the account and press the button of the game you want to play (or **Sign in only**). The Riot Client restarts and signs in.
3. If Riot asks for a captcha or 2FA code, finish it in the Riot window.

The Riot ID and region fill in after the first sign-in.

## Ranks, bans and decay
| What | Source | When it updates |
|---|---|---|
| LoL rank | OP.GG's public MCP server | On launch, every 30 minutes, or with Refresh |
| TFT rank | OP.GG's public profile page | Same |
| Bans | Your Riot Client | While the account is signed in |
| LoL decay (Diamond+) | Your League client | While League is open on that account |

The decay countdown is an estimate between readings. TFT decay is not tracked.

## Privacy and risks
- No server of our own. Rank lookups send the Riot ID and region to op.gg. Passwords and usernames are never sent there.
- Anonymous usage stats, sent to [Aptabase](https://aptabase.com) (privacy-first analytics, EU-hosted):
  - when SwitchDeck is installed and each time it starts;
  - when it has been updated, with the old and new version number;
  - when an account is added (no details);
  - whether a switch worked, and if not, the error type only (for example "wrong password" or "timeout");
  - if the app crashes, the place in the code and the error message, cut to 200 characters.

  Each event also holds the OS and its version, the app version, the language setting and a random ID that changes every session. Aptabase does not store IP addresses. Usernames, passwords, Riot IDs, regions, ranks and account names are never sent. Turn it all off in **Settings → Send anonymous usage stats**.
- Backups contain your passwords, encrypted with the backup password you choose (Argon2id and XChaCha20-Poly1305). Without that password the file can't be opened, by you or anyone else.
- "Forgot PIN?" asks Windows Hello / your Windows password, or Touch ID / your Mac password. Whoever can log in to the computer can therefore reset the PIN.
- Update checks read `update.json` from this repository and the release text from the GitHub API.
- To sign in, the app opens the Riot Client's login page with a debugging connection on `127.0.0.1` and fills the form. While it is open, another program on your computer could connect to it. It is closed after success, error, Cancel or Quit.
- Riot does not support third-party sign-in tools, and sharing accounts may break its Terms of Service. Use at your own risk.
- A Riot update can break sign-in. Captcha and 2FA are never automated.

## Code signing policy
Windows installers are built by GitHub Actions from the public source in this repository and are not built or signed on anyone's personal computer. Only releases built by the workflow in `.github/workflows/release.yml` are submitted for signing.

- Free code signing is provided by [SignPath.io](https://signpath.io), with a certificate from the [SignPath Foundation](https://signpath.org).
- Author, reviewer and approver: the repository owner, [mH8am](https://github.com/mH8am).
- Privacy: SwitchDeck sends only anonymous, opt-out usage stats (install, app start, switch results and crashes, with no account data). See *Privacy and risks* above for every network request it makes.

## Build from source
Requires [Node.js](https://nodejs.org) 20+ and [Rust](https://rustup.rs). On Windows also install the Microsoft C++ Build Tools.
```bash
npm install
npm run tauri dev
```
Installer: `npm run tauri build` (output in `src-tauri/target/release/bundle`).

Tests: `cd src-tauri && cargo test`, and for the interface `npx vite --port 1420` then `npm run test:ui` (runs it in every language against sample data). Tests marked `ignored` talk to a real Riot Client or real rank services.

## Publish a release
Every push to `main` builds macOS and Windows installers into a draft prerelease for the version in `package.json`. Bump the version (in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`) before pushing changes you want to ship, so a published release is never rebuilt. Publishing the draft starts no build.

## Updates
SwitchDeck checks [`update.json`](update.json) on start and every 4 hours:
```json
{ "latest": "0.1.3", "min_supported": "0.1.0", "message": "" }
```
- `latest`: the newest version. Users on an older one see **Update now**, which downloads, installs and restarts the app.
- `min_supported`: anything older is blocked behind an **Update required** screen until it updates.
- `message`: optional text shown with the update.

To ship an update: publish the version's release on GitHub first (the app downloads `latest.json` and the installers from it), then edit `update.json` on github.com. Editing it does not start a build. Update packages are signed with the key in the `TAURI_SIGNING_PRIVATE_KEY` repository secret; keep a copy of that key safe, because without it you can't ship updates to existing installs.

## License
[MIT](LICENSE). The sign-in approach is adapted from another MIT project: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
