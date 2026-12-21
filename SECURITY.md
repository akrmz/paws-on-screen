# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.3.x` | Yes |
| `0.2.x` | Security fixes only |
| `< 0.2.0` | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.
Instead, use GitHub's **Private Vulnerability Reporting** on the
[Security Advisories page](https://github.com/akrmz/paws-on-screen/security/advisories/new)
or contact the maintainer directly via **[@akrmz](https://github.com/akrmz)**.

Please include:
- OS, version, and desktop environment (e.g., Windows 11, Ubuntu 24.04 Wayland, macOS 15).
- PawsOnScreen version or commit SHA.
- Steps to reproduce or proof-of-concept.

## Security Design

PawsOnScreen is engineered with a minimal attack surface:
- **Zero network access & zero telemetry.** The binary makes no outbound HTTP/socket calls and phones home nowhere.
- **No elevated privileges.** Runs strictly as the current user; the Windows installer uses `PrivilegesRequired=lowest` (per-user by default).
- **Hardened local storage.** `config.toml` reads are capped at **64 KB**, reject non-regular files, clamp all parsed values, and save **atomically** (sibling temp file + `sync_all` + `rename`, mode `0o600` on Unix).
- **Safe single-instance locking.** Uses a named Win32 mutex on Windows and an exclusive `flock` opened with `O_NOFOLLOW | O_CLOEXEC` (mode `0o600`) inside a per-user directory on Unix — never a world-writable `/tmp` socket.
- **No external asset parsing.** Every sprite, bitmap font, and icon is compiled directly into the binary as static ASCII tables.
- **Verifiable releases.** Every GitHub Release includes `SHA256SUMS` for all installers, tarballs, and disk images.
