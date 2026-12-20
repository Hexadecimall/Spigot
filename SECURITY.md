# Security and preview limitations

Wine prefixes share the current user's access to host files and devices. They provide no security isolation. Only register trusted runtime directories. Discovery runs the Wine executable with --version. A downloaded runtime runs code from its upstream publisher. Spigot checks the archive against the SHA-256 digest supplied by the same release service. This catches corruption and does not independently authenticate publishers.

Winetricks runs on request using a pinned script and checksum. Its verbs can download and execute additional third-party installers under their own terms. Review those before installing. Back up bottles before changing DLLs or using permanent deletion. Stop apps before cloning a prefix.

The GUI exposes a local Unix socket inside a private session directory for console access and stopping managed tasks. Programs running as the same user can interact with it. Logs can contain paths, account identifiers, arguments or other sensitive content. Redact them before sharing. Report security concerns privately through GitHub security advisories when enabled.

The dependency review found unmaintained transitive packages, including async-std, instant, paste, pin-utils, proc-macro-error2, rustls-pemfile, rustybuzz, ttf-parser, zbus_names, zvariant and zvariant_derive. Track upstream replacements before a stable release. Two dependencies, block and proc-macro-error2, also trigger future Rust compatibility warnings. On macOS, window blur uses private system APIs that may change.
