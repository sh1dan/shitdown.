# Security Policy

## Supported Versions

Only the **latest stable release** of **shitdown.** and the `main` branch are actively supported with security updates. Please verify that a vulnerability still reproduces on the latest release before reporting.

| Version | Supported |
| ------- | --------- |
| Latest release (`v0.1.x`) | :white_check_mark: |
| Older releases | :x: |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security disclosures.

Instead, report security vulnerabilities privately through one of the following channels:

1. **GitHub Security Advisories (preferred):** [Report a vulnerability](https://github.com/sh1dan/shitdown./security/advisories/new)
2. **Email:** `admin@shitdown.cc`

Please include:

- Affected version (from **Tray → About → Copy Info**) and operating system
- Clear reproduction steps or proof-of-concept
- Potential impact (e.g., pixelation/redaction leakage, upload host bypass, privilege escalation, or local file disclosure)

## Scope & Privacy Commitments

- **Uploads:** Only explicit user-triggered uploads are sent to `https://shitdown.cc` over HTTPS (TLS, no redirects, strict host validation).
- **Redaction:** The default Pixelate tool uses fringe-only sampling so interior redacted pixels are never read or leaked.
- **No telemetry:** **shitdown.** collects zero analytics, crash telemetry, or background tracking data.
