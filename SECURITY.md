# Security

## What Nervi exposes

- `nervi-hub` listens on `127.0.0.1:17890` only. Its jobs and timelines live in
  memory and are gone when it stops.
- Every request must name a loopback host (`Host`), and a request from a web
  page must come from a loopback page (`Origin`). Anything else is refused with
  403, so a site you visit cannot read or change your jobs. No response allows
  cross-origin reads.
- There is no token. The only callers left are processes of your own user on
  this machine, and they could read any token a surface could. Cordis's web
  plugin cannot read files at all.
- Remote machines are reached through your own `ssh` (LocalForward to the
  remote machine's own hub). Nervi does not edit `~/.ssh/config` or keep
  credentials.
- Nervi displays status. It never approves, cancels or sends input to an
  agent. Its only actions are Open/Focus, Copy and Log.

## Reporting a vulnerability

Report it privately through GitHub's **Report a vulnerability** button on the
repository's Security tab
(<https://github.com/Corporis/Nervi/security/advisories/new>). Please do not
open a public issue first.

Include the version (`nervi-hub` prints it in `/v1/health` as `release`), your
macOS version and the steps to reproduce. You will get an answer within a
week.
