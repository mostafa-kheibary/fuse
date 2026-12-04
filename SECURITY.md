# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem.

Report it privately through GitHub: open
[a new security advisory](https://github.com/mostafa-kheibary/fuse/security/advisories/new)
(Security tab → Report a vulnerability). Include the Fuse version or commit, how to reproduce the problem,
and what an attacker could do with it.

You will get an acknowledgement on the advisory. Once a fix is released, the advisory is published with credit
to you, unless you ask to stay anonymous.

## Supported versions

Fuse is in early development (0.x). Security fixes go into the latest release only.

## Scope notes

These are known properties of the design, not vulnerabilities, though reports that show a way around them are welcome:

- Lua plugins run in a sandbox with instruction, time and memory limits, but the sandbox is not an operating
  system boundary. Treat third-party plugins as untrusted code and review the permissions they request.
- Themes are JavaScript rendered by a Node process on the server. Uploading a theme is equivalent to running
  code on the server: give the `themes.manage` permission only to people you would trust with server access.
