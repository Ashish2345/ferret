# Security

Ferret reads file names on your drives and can move files when you ask it to, so we
take security problems seriously.

**Please don't open a public issue.** Report it privately through
[GitHub's private vulnerability reporting](../../security/advisories/new) instead.
Say what you found, how to see it, and which Ferret version you used. We'll reply within
a few days and tell you when a fix ships.

Ferret stores everything locally in `%LOCALAPPDATA%\Ferret`. The only thing it can send
over the network is optional AI photo matching, and only after you add your own API key.
