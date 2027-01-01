# SDK version and compatibility policy

Current: **0.1.0 (developer preview)**. The canonical release version is
[`rust/Cargo.toml`](rust/Cargo.toml). Example lockfiles and this guide's
release header are checked by `node plugins/sdk/check-version.mjs`.

| Version | Purpose | Example |
| --- | --- | --- |
| SDK release | SemVer for developer-facing library/tools/docs | `0.1.0` |
| Manifest/wire contract | integer selected/validated by Host and guest | input 1, integration 2 |
| Plugin release | independent release of specific plugin | `1.0.0` in static-note manifest |
| Artifact digest | immutable content identity for validation/approval | SHA-256 |

During 0.x, the interface may change. A patch (`0.1.1`) fixes compatible
bugs/documentation; a minor (`0.2.0`) can add capabilities or revise an
experimental contract, with explicit breaking-change/migration notes. Do not
silently change a published artifact or reuse a released version. Keep existing
wire version semantics compatible; for incompatible contract changes, use a
new wire version and a tested migration or safely reject unsupported imports.
Do not rename stable IDs or rebind existing data implicitly.

## Release checklist

1. Change the canonical crate version, regenerate affected example lockfiles,
   update the Korean/English guide headers, and append a dated changelog entry.
2. Run version/link checks, applicable schema/package validation, old and new
   WASM worker conformance tests and version/migration regression checks.
3. Document supported capabilities, required Host version and remaining limits,
   and distinguish actual tests from proposed features.
4. For an authorized release, use an immutable commit and `sdk-v<version>`
   release tag. Publish source, package artifacts/checksums and guide together.
   No release tag or registry publication has been made for this preview.

## When to promote to 1.0.0

Do so only after a native import/registration/update path is delivered and
verified across supported platforms, the same SDK supports input, integration
and optional plugin-owned Agent/Workflow execution through the shared
Controller/log/FAB, and a third provider is independently implemented without
Host modifications. Also require documented and verified version negotiation,
external-account test fixtures, secure authorization, durable state/recovery,
compatibility/migration fixtures, and a usable developer guide with repeatable
build/test tooling. See [stabilization gates](../integration-sdk/DESIGN_REVIEW.md).
At 1.0, incompatible public API changes require a major version; maintain a
compatibility matrix and a documented deprecation/migration path.

한국어 요약: 0.1.0은 개발자 프리뷰이며 Cargo 버전이 기준이다. SDK 릴리즈,
Manifest/Wire 프로토콜, Plugin 릴리즈, digest를 혼동하지 않는다. 0.x는
호환 수정 Patch, 기능 확장/실험 계약 변경 Minor를 사용하고 호환성 변경은
명시한다. 1.0은 실제 설치·이벤트/복구·Agent 통합 및 독립 개발자가 Host를
수정하지 않고 세 번째 Plugin을 만들 수 있는 검증을 마친 이후에만 승격한다.
