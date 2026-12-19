# Security policy

## Supported versions

Notare has not had a release yet. Until 1.0, only the latest code on `main`
receives security fixes.

## Reporting a vulnerability

Please do not report security problems in public issues, discussions or pull
requests.

Report them privately through GitHub:
[open a private security advisory](https://github.com/Notare-Software/notare/security/advisories/new)
(Security tab, then "Report a vulnerability"). Include:

- what the problem is and what an attacker could do with it,
- the steps or a file that reproduces it (for example a crafted `.notare` or
  MusicXML file),
- the version or commit you tested.

We aim to acknowledge a report within 5 working days and to agree a disclosure
date with you once a fix is ready. We will credit you in the advisory unless you
ask us not to.

## Scope

Of most interest are problems in the code that reads untrusted input: the
`.notare` and `.notare.json` loaders, ZIP handling, MusicXML import, and the
WebAssembly and Dart bindings used by the viewers.
