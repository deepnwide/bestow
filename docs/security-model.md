# Security model

This document is the security contract for bestow, the relay server and the phone apps.
**Assume the attacker has read every line of this repository.** Nothing below depends on
code being secret. The relay server and the apps live in a separate repository and must
meet the requirements marked **[server]** and **[app]**.

## Assets

| Asset | Where it exists |
|---|---|
| The secret value the user types | User's input field → shell pipe, private child stdin, selected .env file or verified askpass caller (desktop), or phone → encrypted → desktop |
| The command line and host name | Desktop; encrypted on the way to the phone |
| Device private keys | macOS Keychain (desktop), Secure Enclave / Android Keystore (phone). Never exported |
| Push tokens | Relay database |

## Attackers

| Attacker | Can |
|---|---|
| A1. The AI agent itself (or a prompt injection driving it) | Run any shell command as the user, read files the user can read, set environment variables, choose the command line |
| A2. Anyone on the internet | Read this code, call the relay API, guess identifiers |
| A3. The relay operator, or someone who breaches the relay | Read and change the relay database and code |
| A4. A network observer | See traffic metadata |

Out of scope: malware running as the user with access to process memory or the Keychain; a stolen, unlocked phone.

## Guarantees and how they are enforced

### Local (bestow)

One executable handles pipes and askpass. The parent path selects the askpass code path. For Git and SSH, verify the live signature, command and output pipe before accepting input and again before returning the answer. For macOS sudo use `bestow mac-admin -- sudo /usr/bin/command args`. The setuid process can hide its arguments and pipe endpoints. bestow starts the system sudo with -k and -A, no stdin and an absolute askpass path. The helper checks its direct parent against the restricted, root-owned setuid image on the read-only system volume, then checks the live launcher signature, code hash, executable path and full command. Only that launcher can initiate this flow. The password goes to sudo through its askpass pipe. A policy allowing passwordless execution can run without a prompt. The target must be a protected executable. The command can read other files or scripts, so review every argument. The standalone Mac CLI uses the file-based Keychain. It disables interactive Keychain UI before each operation and stops that operation if it cannot verify this setting. It never unlocks the Keychain or broadens an ACL. Keep the Developer ID team and the signing identifier `com.simhong.bestow.cli` stable across updates.

A computer retains one confirmed phone. Each pairing uses a fresh non-exportable signing key. The saved record contains the pairing ID, mutual-confirmation flag and phone public keys. Neither prompts nor answers are stored there.

| # | Guarantee | Enforcement |
|---|---|---|
| L1 | Avoid sending the value directly to the model | For shell delivery match both macOS pipe endpoints to a sibling's stdin. Reject plain capture, ambiguous readers, common printers and inline interpreters. Direct mode starts the command after approval and suppresses both output streams |
| L2 | Confirm the destination | Display the actual path and quoted arguments, current directory for local tools, or file path and key. Refuse missing, ambiguous control characters and commands over 800 bytes. Recheck the approved target before delivery |
| L3 | File updates are explicit | Replace one key or a login pair by same-directory atomic rename, mode 0600. Reject symlinks, hard links, unsafe modes, duplicate target keys and changes detected during approval |
| L4 | External input requires independent trust | Confirm a new or changed user provider on the Mac or use administrator policy. Recheck its digest. Never forward raw provider errors |
| L5 | Askpass checks the actual caller | Require pipe output and complete arguments. Check the Apple signature for Git and SSH and the system image plus the signed launcher for sudo. Recheck before answering. Unknown callers fail closed |
| L6 | Review each destination | Built-in phone delivery uses mutually confirmed keys. GitHub and Cloudflare receivers contact their own services. Local installations and wrappers carry an explicit trust warning |

These controls reduce accidental disclosure to an agent. The command, target and ID are visible to the agent and must never contain a secret. A user-approved tool can log or persist what it reads, and the agent may later read an accessible file or invoke a credential store. The Mac account, trusted tool installation, login, SDKs, working directory, project configuration, and selected service account remain within the trust boundary. An attacker with the same OS privileges can change these or impersonate a prompt. Review them before approving. With `--`, rejection leaves the destination untouched. The shell starts a pipeline receiver before approval. It may act on empty stdin even after denial, and its own output is visible to the agent. A pipe match identifies only the immediate reader at the time of each check. Wrappers, other inherited descriptors, renamed tools, scripts, in-process changes and downstream commands can still expose input. The printer list is a guard against mistakes. An unknown or changed local executable triggers a review warning. Local path and SHA-256 records in `~/.bestow-trust` are writable by the account and are not proof of origin. After delivery, a network failure can leave the service outcome uncertain.

`env-file` intentionally writes plaintext. A private temporary file exists during the atomic update. Backups, indexing and later reads are outside bestow's control. Keep these files out of version control. Askpass confirms the immediate supported system process, not every later use of the credential.

### Pairing

| # | Guarantee | Enforcement |
|---|---|---|
| P1 | Only the user's phone gets paired | QR shows `pairing_id` and the desktop public key in a **window on the user's screen**, not in the terminal. After the phone accepts, both sides show a 6-digit code derived from a QR-only secret and all three public keys; the user confirms on **both devices**. Each verifies the peer signature and QR-bound proof before saving the pairing |
| P2 | Abandoned pairings cannot be claimed later | One acceptance per offer. Incomplete sessions expire after 10 minutes, including accepted offers awaiting either confirmation |
| P3 | Identifiers cannot be guessed | `pairing_id` and `request_id` are 128-bit random values |

### Relay protocol

[Wire format and test vectors](relay-v1.md). The relay sees source IPs, routing IDs, timing, message sizes, public keys, push registration and the answer kind.
A compromised relay can delay or drop traffic. Each device checks the other device’s signed proof locally.
A later compromise of the phone’s HPKE private key can expose previously recorded requests encrypted to that key. Replies use fresh per-request keys.

| # | Guarantee | Enforcement |
|---|---|---|
| R1 | The relay never sees secrets or commands | Request body encrypted to the phone key; value encrypted to a one-time desktop key (HPKE P-256, AES-256-GCM) |
| R2 | The relay cannot forge requests to phish the user | Every request is signed by the desktop key; the app verifies before showing anything **[app]** |
| R3 | The relay cannot forge answers | The phone signs the answer kind and payload. Desktop verifies against the paired key. A denial has no payload and is always free |
| R4 | Old messages cannot be replayed | Signatures cover `request_id` and `expires_at`; desktop accepts only its own pending request; app refuses expired ones |
| R5 | Past answers stay safe if a desktop key leaks | One-time key per request for the answer |
| R6 | Push notifications omit commands and input values | Custom data contains only `request_id`. APNs receives generic localization keys **[server]** |

### Relay server **[server]**

| # | Requirement |
|---|---|
| S1 | Every pairing, mailbox and purchase operation requires the caller's valid device signature (desktop key for requests, phone key for accept/response/fetch). Knowing an id is never enough |
| S2 | Signed messages carry a timestamp and nonce; reject outside ±60 s or reused nonces |
| S3 | Only the authenticated relay may access its database. SQLite storage stays inside the Durable Object, accessible only through the server binding. Clients have no database endpoint or credentials |
| S4 | Size limits on every body; TTL ≤ 180 s; answers deleted on read |
| S5 | Rate limits per IP and per pairing; cap concurrent long polls |
| S6 | No logging of bodies, push tokens or IPs beyond what abuse control needs |
| S7 | **Fail closed:** no unsigned mode grants access to devices, mailboxes or purchases. Ad callbacks require the ad network signature. Optional, unauthenticated daily counters cannot affect access or credits |
| S8 | Push authorization uses a short-lived identity scoped to the deployed relay and message creation. Never store credentials in either repository or ship them to clients |

### Apps **[app]**

| # | Requirement |
|---|---|
| A-1 | Private key generated in Secure Enclave / Keystore (StrongBox if available), non-exportable |
| A-2 | Require a fresh biometric check after input and immediately before sending the value for each approval. A denial contains no secret and requires no additional biometric check. The optional launch lock is independent |
| A-3 | Show `command`, `host` and `warning` exactly; warnings default to deny |
| A-4 | Never log or cache the typed value; block screenshots on the input screen where the OS allows |
| A-5 | Let the user revoke a pairing; revocation deletes it on the relay |
| A-6 | Keep ad SDK calls and views off the input screen. The first send of each local day is ad-free, tracked by the app. For ad-funded approval, let the user opt in, dismiss the ad and confirm server credit before constructing the input UI. If an ad is unavailable, the server permits a request-specific fallback without a daily limit. Never share commands, typed values or clipboard contents with ad or analytics SDKs. Denial needs no ad. |

A-6 separates screens and data flows. An SDK in the same process is still part of the trusted code base.

## Supply chain

- Dependencies pinned in `Cargo.lock`; `cargo audit` in CI **(todo)**.
- For releases, verify the pinned tag, SHA-256, the Developer ID signature and notarization as described in [INSTALL.md](../INSTALL.md).
- Install docs fetch only from this repository.

## Reporting

See [SECURITY.md](../SECURITY.md).
