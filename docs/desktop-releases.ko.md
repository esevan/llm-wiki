# 데스크톱 릴리스

[English](desktop-releases.md) | **한국어**

GitHub Actions의 **Desktop installers**가 Windows x64(MSI·NSIS),
Debian/Ubuntu x64(DEB), macOS(Apple silicon·Intel용 DMG)를 만듭니다.
`release/desktop-installers` 브랜치는 검증용 Actions 파일만 만들고
릴리스를 공개하지 않습니다.

macOS에는 Developer ID Application 인증서와 Apple 공증이 필요합니다.
실행 전에 다음 GitHub Actions 시크릿을 등록합니다.

| 시크릿 | 값 |
| --- | --- |
| `APPLE_CERTIFICATE` | 암호가 설정된 Developer ID Application PKCS#12의 Base64 |
| `APPLE_CERTIFICATE_PASSWORD` | PKCS#12 암호 |
| `APPLE_API_KEY` | App Store Connect API 키 ID |
| `APPLE_API_ISSUER` | App Store Connect 발급자 ID |
| `APPLE_API_KEY_BASE64` | 공증용 API 키 `.p8` 파일의 Base64 |

시크릿을 코드, 릴리스 노트, 채팅에 넣지 않습니다. 러너는 임시 키체인에
인증서를 등록하고 앱과 디스크 이미지가 공증 검증을 통과하는지 확인합니다.
Windows 설치 파일에는 Authenticode 서명이 없습니다.

공개 배포 시 검토된 커밋에 `src-tauri/tauri.conf.json` 버전과 동일한
`v<버전>` 태그를 붙입니다. 모든 패키지가 생성되고 프런트엔드 회귀
테스트가 통과하면 릴리스 초안이 만들어집니다. 파일과 SHA-256 값을 확인하고
기본 설치 동작을 점검한 뒤 초안을 수동으로 공개합니다. 공개한 버전의
태그를 옮기지 않습니다.
