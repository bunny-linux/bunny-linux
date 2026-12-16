#!/bin/sh
# The website's download page (site/download.html): "Before you install",
# "How it works" and a before/after of a real emerge error. bunny itself is
# unchanged; this checks that what the page shows is what bunny really does
# on a real system.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

section "The before/after: bunny explains the swtpm error as the page shows"
# The same captured emerge message the page shows on its left.
cat > "$HOME/swtpm-error.txt" <<'EOF'
emerge: there are no ebuilds built with USE flags to satisfy "net-libs/gnutls:=[pkcs11,tools]".
!!! One of the following packages is required to complete your request:
- net-libs/gnutls-3.8.13::gentoo (Change USE: +pkcs11 +tools)
(dependency required by "app-crypt/swtpm-0.10.2::gentoo" [ebuild])
(dependency required by "app-crypt/swtpm" [argument])
EOF
b explain "$HOME/swtpm-error.txt"
refuse "no panic" "panicked at"
expect "the title the page shows" "swtpm needs gnutls built with these features turned on: pkcs11, tools."
expect "what it changes" "This only rebuilds gnutls; nothing else changes."
expect "the fix's first line" "Fix: add this to your bunny.toml, then run \`bunny switch\` again:"
expect "the block to add" '[pkg."net-libs/gnutls"]'
expect "the flags to add" 'use = ["pkcs11", "tools"]'

section "\"How it works\": the commands it names exist"
for cmd in plan switch rollback; do
    b "$cmd" --help
    status_is "bunny $cmd --help works" 0
done

section "\"If it won't start\": the undo entry the page names"
b rollback list
refuse "rollback list doesn't panic" "panicked at"

look "Open site/download.html (or tools/build-site.sh, then http://localhost:8000/download.html) and read \"Before you install\" and \"How it works\""

finish
