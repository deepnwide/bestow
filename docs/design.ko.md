# bestow 설계 초안

LLM 에이전트가 비밀번호·토큰을 **쓰되 보지는 못하게** 하는 도구.
LLM은 핸들(`a7k2`)만 알고, 값은 사용자가 승인한 명령의 자식 프로세스에만 전달된다.

## 원칙

1. 비밀 값은 어떤 도구 결과로도 LLM 컨텍스트에 들어가지 않는다.
2. 값은 `bestow exec`가 띄운 자식 프로세스의 stdin/env로만 전달된다. `bestow`의 stdout으로는 절대 나가지 않는다.
3. 모든 사용은 사용자 승인(랩탑 팝업 또는 iPhone)을 거치고, 승인 화면에는 실제 실행될 명령 전체가 보인다.

## 인터페이스 고정 (2026-12-17 결정)

- 에이전트가 쓰는 형태는 **`bestow <id> | <명령>`** 하나로 고정. MCP 없이 짧은 스킬로 안내.
- `bestow`는 stdout이 FIFO일 때만 값을 내보내고, 부모 셸 명령줄(파이프라인 전체)을 승인 화면에 보여준다.
- 이후 확장(폰 입력, Windows·Linux, 저장된 비밀)은 내부만 교체하고 이 형태는 유지.
- 이 형태로 안 되는 경우만 별도 경로: env·인자 전용 명령(`bestow exec`), 웹 로그인(확장), GUI 입력창, 소비자가 값을 재출력하는 경우(출력 가림 훅).
- 아래 "구성요소"의 MCP 서버는 필수에서 제외(필요 시 선택).

## 구성요소

| 구성요소 | 역할 |
|---|---|
| `bestowd` (macOS 데몬) | 비밀 보관(Keychain/메모리), 핸들 발급·만료, 승인 요청, iPhone 중계 연결 |
| `bestow exec <handle> -- <cmd>` | 데몬에서 값을 받아 자식에게 stdin/env로 전달. 소비자 허용목록 검사. 자식 출력에서 값 가림 |
| MCP 서버 | `request_secret(name, intended_cmd)` → 승인 후 핸들 반환. `list_secrets()`는 이름만 |
| 승인 팝업 (macOS) | 요청 세션, 비밀 이름, 명령 전체 표시. 이번 한 번 / 이 세션 동안 이 명령만 |
| iOS 앱 | 푸시로 요청 수신, Face ID 후 값 입력 또는 승인, 종단간 암호화로 데몬에 전달 |
| Claude Code 훅 | 아래 방어층 ①~③ |

## 데스크톱: macOS + Windows + Linux

| 항목 | macOS | Windows | Linux |
|---|---|---|---|
| 키 보관 | Keychain | Credential Manager / DPAPI | Secret Service (libsecret) |
| 데몬 IPC | Unix 소켓 | Named pipe | Unix 소켓 |
| 상주 | launchd | 서비스 / 시작프로그램 | systemd user unit |
| 승인 팝업 | 공통 UI(Tauri 등) 또는 OS별 네이티브 | 〃 | 〃 |

- 언어 후보: **Rust** (데몬·`bestow` CLI·훅을 한 바이너리로, 크로스 컴파일, `keyring` 계열 크레이트로 OS 키 보관 추상화). 대안 Go.
- 훅은 셸 스크립트 대신 `bestow hook pre` / `bestow hook post` 하위 명령으로 제공 → OS 무관.
- 데스크톱 HPKE도 모바일과 같은 스위트(P-256)로, 공통 테스트 벡터로 교차 검증.

## 웹 로그인: 브라우저 확장

LLM 브라우저 도구의 `type`은 LLM이 값을 직접 생성해야 하므로 사용 불가. 대신:

- MCP `fill_login(site, handle)` → 사용자 승인 → 확장이 데몬에서 값을 받아 입력칸에 직접 채우고 제출.
- **도메인 고정**: 비밀마다 등록 도메인에서만 채움(피싱 유도 차단).
- **2FA**: 모바일 앱에 TOTP 보관 후 승인 시 함께 채우거나, 사용자가 폰에서 입력.
- ⚠️ 로그인 후 세션 쿠키는 LLM이 쓸 수 있음(`document.cookie` 등). 승인 화면에 "로그인 상태가 에이전트에 넘어감"을 명시.
- 보조 경로: `bestow exec a7k2 -- node login.js`(Playwright 스크립트가 env로 받아 입력). 입력 후 칸 비우기·이동 필요.
- 대상 브라우저: 미결정(Chrome / Edge / Firefox / Safari).

## 대화형 비밀번호·PIN 입력

| 상황 | 방법 |
|---|---|
| 터미널 프롬프트 + askpass 지원 (`sudo`, `ssh`, `git`, `gpg`) | `bestow askpass`를 제공. `SUDO_ASKPASS` / `SSH_ASKPASS` / `GIT_ASKPASS` / gpg `pinentry-program`으로 지정 → 호출되면 승인 후 값 반환 |
| 터미널 프롬프트, askpass 미지원 | `bestow exec --pty --on "Password:"=a7k2 -- <cmd>`: 가상 터미널에서 프롬프트 문구를 기다렸다가 값 입력(expect 방식). 출력 가림 적용 |
| 앱 자체 GUI 입력창 | 승인 후 데몬이 OS 입력 주입으로 포커스된 칸에 타이핑. 대상 창(앱·창 제목)을 승인 화면에 표시하고 일치할 때만 입력 |
| OS 보안 대화상자 (macOS 인증창, Windows UAC) | 합성 입력이 막힐 수 있음 → 사용자가 직접 입력하도록 알림만 |
| 웹 페이지 안의 PIN 패드(무작위 자판 등) | 범위 밖 |

## 방어층 (Claude Code)

| 층 | 시점 | 내용 |
|---|---|---|
| ① `Read` deny | 실행 전 | 비밀 관련 경로 읽기 차단 |
| ② PreToolUse | 실행 전 | 핸들·경로가 든 명령 중 `bestow exec <허용 소비자>` 외 거부. 외부 유출(`curl …`) 차단은 여기서 |
| ③ PostToolUse | 실행 후 | 출력에 발급 중 비밀(원문·base64·URL인코딩)이 있으면 `updatedToolOutput`으로 가림. 비교는 데몬이 함 |

근거: https://code.claude.com/docs/en/hooks.md , https://code.claude.com/docs/en/permissions.md (문서 기준, 실동작 미검증)

## iPhone → 데스크톱 종단간 암호화

### 페어링 (1회)

1. 데몬이 Mac 키쌍 생성, QR 표시: `{mac_pubkey, relay_url, pairing_id}`.
2. iPhone이 QR 스캔, 자기 키쌍 생성(Secure Enclave 가능 시), 공개키를 중계로 전송.
3. 양쪽 화면에 같은 6자리 확인 코드(두 공개키 해시) 표시 → 사용자가 일치 확인. 중계 서버의 키 바꿔치기 방지.

### 요청 한 건

```
bestowd ──(요청: iPhone 공개키로 암호화)──▶ 중계 ──APNs 푸시(요청 id만)──▶ iPhone
iPhone: 요청 복호화 → "gh auth login --with-token / 세션 X" 표시 → Face ID → 값 입력
iPhone ──(값: Mac 공개키로 HPKE 암호화 + iPhone 키 서명)──▶ 중계 ──▶ bestowd 복호화
```

- 중계·Apple은 암호문과 요청 id만 본다. 명령 텍스트도 암호화한다.
- 재전송 방지: 응답은 `request_id + nonce + 만료시각`을 서명에 포함, 데몬은 대기 중인 요청에만 수락.
- 푸시 페이로드에는 요청 id만. 본문은 앱이 열릴 때 중계에서 받아 복호화.

### bestow ↔ 앱 연결 (데몬 없이)

`bestow`가 응답까지 살아서 기다리므로 MVP에는 상주 데몬 불필요.

1. `bestow pair`: 터미널 QR → 앱 스캔 → 공개키 교환 + 6자리 확인. 데스크톱 장기 키는 Keychain(서명 전용).
2. 요청마다 `bestow`가 **임시 키쌍** 생성.
3. 요청 `{id, 파이프라인, 호스트명, 임시 공개키, 만료}`를 폰 키로 암호화 + 데스크톱 키로 서명 → 중계 → 푸시(요청 id만).
4. 앱: 서명 검증 → 명령 표시 → 생체 인증 → 값 입력 → 임시 공개키로 HPKE 암호화 → 중계.
5. `bestow`가 롱폴링으로 수신 → 복호화 → 파이프로 출력 → 임시 키 폐기.

- Mac 팝업과 폰 동시 표시, 먼저 응답한 쪽 채택 후 다른 쪽 취소. 설정으로 "폰만" 가능.
- 중계 API 초안: `POST /pair`, `POST /requests`, `GET /requests/{id}`, `POST /requests/{id}/response`, `GET /requests/{id}/response?wait=60`(1회 읽기 후 삭제). 모든 호출은 기기 키 서명으로 인증.

### 모바일 플랫폼: iOS + Android 둘 다

| 항목 | iOS | Android |
|---|---|---|
| 푸시 | APNs | FCM |
| 하드웨어 키 | Secure Enclave (P-256) | Android Keystore / StrongBox (P-256) |
| HPKE | CryptoKit | Tink |
| 생체 인증 | Face ID / Touch ID (LocalAuthentication) | BiometricPrompt |

- 암호 스위트는 양쪽 하드웨어 키가 공통으로 지원하는 쪽으로 고정: **HPKE DHKEM(P-256, HKDF-SHA256) + HKDF-SHA256 + AES-256-GCM**, 서명 ECDSA P-256.
- 프로토콜 메시지 형식은 플랫폼 중립(JSON + base64url 또는 CBOR)으로 정의하고, 교차 테스트 벡터를 둔다.

### 중계: 자체 중계로 결정

CloudKit은 Android에서 못 쓰므로 탈락. 같은 LAN은 보조 경로로만.

- 중계(Cloudflare Worker 또는 Supabase Edge 등)는 암호문 보관 + 푸시 발송만.
- 푸시는 FCM 하나로 통일 가능(FCM이 iOS는 APNs로 전달). 이 경우에도 APNs 키를 FCM 프로젝트에 등록해야 함.
- 중계가 아는 것: 기기 푸시 토큰, 페어링 id, 암호문, 시각. 비밀·명령 텍스트는 모름.
- **서비스로 배포하므로 서버 필수.** 푸시 발송 키(APNs/FCM)를 클라이언트에 넣으면 누구나 전 사용자에게 푸시 가능해지므로 키는 서버에만 둔다.
- 서버 책임은 최소: (1) 페어링 등록, (2) 암호문 우체통(짧은 TTL, 읽으면 삭제), (3) 페어링된 기기에만 푸시 발송, (4) 남용 방지(요청 빈도 제한).
- 계정 없이 페어링 id + 기기 서명으로 인증하는 방식을 우선 검토(개인정보 최소화).

## 미검증 항목

- Claude Code Bash에서 stdout이 TTY가 아닌지
- PostToolUse `updatedToolOutput`이 Read 도구 출력에도 적용되는지
- Codex·Antigravity의 실행 전 훅 지원
- CryptoKit HPKE 지원 OS 버전, Mac Secure Enclave 키 사용 조건
- APNs 사용에 필요한 Apple Developer Program 비용
- Tink HPKE의 Android 지원 범위, Android Keystore에서 P-256 ECDH 가능한 API 레벨
- FCM으로 iOS 푸시까지 통일할 때 제약
- OS 보안 대화상자(macOS 인증창, Windows UAC 보안 데스크톱)가 합성 입력을 막는지
- 3개 OS에서 GUI 입력 주입에 필요한 권한(손쉬운 사용 권한, Wayland 제약 등)
- Rust HPKE 크레이트의 P-256 지원·성숙도, `keyring` 계열 크레이트의 3개 OS 지원 범위
- 1Password `op run`/`op inject`와 겹치는 범위
- 이름 `bestow`의 GitHub·패키지 저장소 중복

## 다음 결정

- [ ] 1단계 범위: macOS MVP 먼저 / iOS 동시
- [x] 모바일: iOS + Android
- [x] 중계: 자체 중계
- [x] 모바일 구현 방식: 네이티브 각각 (iOS Swift, Android Kotlin)
- [x] 형태: 서비스로 배포 → 중계 서버 운영
- [x] 데스크톱 대상: macOS + Windows + Linux
- [x] 데스크톱 언어: Rust
- [ ] 승인 팝업 UI: 공통(Tauri 등) / OS별 네이티브
- [x] 브라우저 확장 포함
- [ ] 확장 대상 브라우저
- [ ] 계정 모델: 계정 없음(페어링만) / 계정 있음
- [ ] 수익 모델
- [ ] 중계 호스팅: Cloudflare Worker / Supabase Edge / 기타
- [ ] 비밀 보관 위치: Mac Keychain / iPhone 보관 후 매번 전송
