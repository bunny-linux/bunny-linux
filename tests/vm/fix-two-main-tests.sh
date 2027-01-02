#!/bin/sh
# The two tests that failed on main on January 2: quieter-firefox gave
# Firefox only 60 seconds to answer, and update-keep-going wanted screen only
# once in bunny.lock, which names it twice now. bunny is unchanged.
# failure case: a Firefox that never answers is still a failure, said in one line, and nothing of it keeps running
# needs: file tests/vm/helpers/ask-firefox.py
# needs: file tests/vm/helpers/update-retry.sh
# needs: file tests/vm/quieter-firefox.sh
# needs: file tests/vm/update-keep-going.sh
# shellcheck disable=SC2154,SC2034 # $out, $code and $failed are lib.sh's
. "$HOME/lib.sh"

# In place of Firefox: it opens the same door, and answers the first request
# after $SLOW seconds.
stand_in=$(mktemp -d)
cat > "$stand_in/firefox-bin" <<'PY'
#!/usr/bin/env python3
import json, os, socket, time
server = socket.socket()
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", 2828))
server.listen()
print("made up: starting", flush=True)
conn = server.accept()[0]
def send(what):
    text = json.dumps(what)
    conn.sendall(f"{len(text)}:{text}".encode())
send({})
time.sleep(int(os.environ["SLOW"]))
while True:
    size = b""
    while (c := conn.recv(1)) not in (b":", b""):
        size += c
    if not size:
        break
    number = json.loads(conn.recv(int(size)))[1]
    send([1, number, None, {"value": "policies made up"}])
PY
chmod +x "$stand_in/firefox-bin"

# ask <seconds before it answers> [seconds the test waits, 300 as usual]
ask() {
    out=$(PATH="$stand_in:$PATH" SLOW="$1" FIREFOX_WAIT="${2:-300}" \
        timeout 400 python3 "$HOME/ask-firefox.py" 2>&1)
    printf '%s\n' "$out" | sed 's/^/      | /'
}

section "failure case: a Firefox that never answers"
ask 1000 5
expect "it says so" "Firefox didn't answer within 5 seconds"
expect "and what Firefox printed" "Firefox said: made up: starting"
refuse "no Python error in its place" "Traceback"
if pgrep -f "$stand_in/firefox-bin" >/dev/null; then
    fail "it isn't left running" "$(pgrep -af "$stand_in/firefox-bin")"
else
    pass "it isn't left running"
fi

section "A Firefox that needs more than a minute"
ask 65
expect "its answer is waited for" "policies made up"
rm -rf "$stand_in"

# Both tests as they are now, one after the other. Their own PASS and FAIL
# lines count here.
section "quieter-firefox, all of it"
sh "$HOME/quieter-firefox.sh" || failed=1
section "update-keep-going, all of it"
sh "$HOME/update-keep-going.sh" || failed=1
finish
