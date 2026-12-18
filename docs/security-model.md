# Security model

This document is the security contract for bestow, the relay server and the phone apps.
**Assume the attacker has read every line of this repository.** Nothing below depends on
code being secret. The relay server and the apps live in a separate repository and must
meet the requirements marked **[server]** and **[app]**.

## Assets

| Asset | Where it exists |
|---|---|
| The secret value the user types | User's input field → pipe/askpass caller (desktop), or phone → encrypted → desktop |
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

### Local (bestow, bestow-askpass)

| # | Guarantee | Enforcement |
|---|---|---|
| L1 | A1 never receives a typed value through bestow's output | Value written only when stdout is a FIFO; stand-alone runs and file redirects are refused |
| L2 | The user sees who receives the value | Full parent command line shown before input; warnings for `$(…)` and printing consumers; default button Deny |
| L3 | No way to read a value back | bestow stores nothing; no `get` command |
| L4 | A1 cannot steal values by swapping the provider | A provider only returns a value; it never receives one. A fake provider can only make one up |
| L5 | Config and key files cannot be swapped by other users | Refuse a config/key file or provider binary that is group- or world-writable **(todo)** |
| L6 | No network use unless the user paired a phone | Phone code paths run only with a stored pairing **(todo)** |

### Pairing

| # | Guarantee | Enforcement |
|---|---|---|
| P1 | Only the user's phone gets paired | QR shows `pairing_id` and the desktop public key in a **window on the user's screen**, not in the terminal. After the phone accepts, both sides show a 6-digit code derived from both public keys; the user confirms they match **on the desktop window**. A1 or A2 accepting first produces a different code |
| P2 | Abandoned pairings cannot be claimed later | Offer expires after 10 minutes; accepted once |
| P3 | Identifiers cannot be guessed | `pairing_id` and `request_id` are 128-bit random values |

### Relay protocol

| # | Guarantee | Enforcement |
|---|---|---|
| R1 | The relay never sees secrets or commands | Request body encrypted to the phone key; answer encrypted to a one-time desktop key (HPKE P-256, AES-256-GCM) |
| R2 | The relay cannot forge requests to phish the user | Every request is signed by the desktop key; the app verifies before showing anything **[app]** |
| R3 | The relay cannot forge answers | Answers are signed by the phone key; desktop verifies |
| R4 | Old messages cannot be replayed | Signatures cover `request_id` and `expires_at`; desktop accepts only its own pending request; app refuses expired ones |
| R5 | Past answers stay safe if a desktop key leaks | One-time key per request for the answer |
| R6 | Push notifications leak nothing | Payload contains `request_id` only **[server]** |

### Relay server **[server]**

| # | Requirement |
|---|---|
| S1 | Every route verifies the caller's device signature before reading or writing (desktop key for requests, phone key for accept/response/fetch). Knowing an id is never enough |
| S2 | Signed messages carry a timestamp and nonce; reject outside ±60 s or reused nonces |
| S3 | Database reachable only through the server function (RLS on, no client policies). The client-side API key is public by design and grants nothing |
| S4 | Size limits on every body; TTL ≤ 180 s; answers deleted on read |
| S5 | Rate limits per IP and per pairing; cap concurrent long polls |
| S6 | No logging of bodies, push tokens or IPs beyond what abuse control needs |
| S7 | **Fail closed:** the server refuses all traffic until signature verification is implemented, unless an explicit development flag is set in a non-production project |
| S8 | Push credentials stored only as server secrets, never in either repository |

### Apps **[app]**

| # | Requirement |
|---|---|
| A-1 | Private key generated in Secure Enclave / Keystore (StrongBox if available), non-exportable |
| A-2 | Biometric confirmation before each answer |
| A-3 | Show `command`, `host` and `warning` exactly; warnings default to deny |
| A-4 | Never log or cache the typed value; block screenshots on the input screen where the OS allows |
| A-5 | Let the user revoke a pairing; revocation deletes it on the relay |

## Supply chain

- Dependencies pinned in `Cargo.lock`; `cargo audit` in CI **(todo)**.
- Release binaries built in CI and signed **(todo)**.
- Install docs fetch only from this repository.

## Reporting

See [SECURITY.md](../SECURITY.md).
