#!/bin/sh
# The Guide's "Quieter Firefox": the policies file kept with the config, put
# in place by bunny, and really used by Firefox (asked through its own
# remote control, with no window). Uses the ready-made package, so nothing
# big is compiled.
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

here=/etc/firefox/policies/policies.json
yes_to_all() { printf 'y\ny\ny\ny\ny\ny\ny\ny\n'; }

# What Firefox itself says: "active", "inactive" or "failed", the policies it
# uses, and three settings they change.
ask_firefox() {
    out=$(timeout 240 python3 "$HOME/ask-firefox.py" 2>&1)
    printf '%s\n' "$out" | sed 's/^/      | /'
}
cat > "$HOME/ask-firefox.py" <<'PY'
import json, os, shutil, socket, subprocess, tempfile, time

profile = tempfile.mkdtemp()
env = dict(os.environ, HOME=profile, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS="1")
firefox = subprocess.Popen(
    ["firefox-bin", "--headless", "--marionette", "--profile", profile],
    env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(120):
        try:
            conn = socket.create_connection(("127.0.0.1", 2828), 2)
            break
        except OSError:
            time.sleep(1)
    else:
        raise SystemExit("Firefox didn't start")
    conn.settimeout(60)

    def read():
        size = b""
        while (c := conn.recv(1)) != b":":
            size += c
        data = b""
        while len(data) < int(size):
            data += conn.recv(int(size) - len(data))
        return json.loads(data)

    def tell(name, args, number=[0]):
        number[0] += 1
        text = json.dumps([0, number[0], name, args])
        conn.sendall(f"{len(text)}:{text}".encode())
        answer = read()
        if answer[2]:
            raise SystemExit(answer[2]["message"])
        return answer[3]

    read()
    tell("WebDriver:NewSession", {})
    tell("Marionette:SetContext", {"value": "chrome"})
    ask = {"sandbox": "system", "args": [], "script": """
        const p = Services.policies, s = Services.prefs;
        const state = {[p.INACTIVE]: "inactive", [p.ACTIVE]: "active", [p.FAILED]: "failed"};
        const is = name => s.getPrefType(name) ? s.getBoolPref(name) : "not set";
        return "policies " + state[p.status] + "\\n"
          + "using: " + Object.keys(p.getActivePolicies() || {}).join(" ") + "\\n"
          + "telemetry kept: " + is("toolkit.telemetry.archive.enabled") + "\\n"
          + "sponsored stories: " + is("browser.newtabpage.activity-stream.showSponsored") + "\\n"
          + "chatbot: " + is("browser.ml.chat.enabled");
    """}
    # Firefox sets the sponsored stories only once its new tab page has started,
    # after the window: ask again until it's there, for a minute at most.
    for _ in range(20):
        time.sleep(3)
        said = tell("WebDriver:ExecuteScript", ask)["value"]
        if "not set" not in said:
            break
    print(said)
    # Still not there: the new tab page is what sets the sponsored stories, so
    # say whether it started, and what Firefox itself complained about.
    if "not set" in said:
        ask["script"] = """
            const { AboutNewTab } = ChromeUtils.importESModule(
              "resource:///modules/AboutNewTab.sys.mjs");
            const errors = Services.console.getMessageArray()
              .map(message => String(message.message))
              .filter(text => /error|exception/i.test(text));
            return "why not: new tab page started: "
              + Boolean(AboutNewTab.activityStream?.initialized) + "\\n"
              + errors.slice(-10).map(text => "why not: " + text.slice(0, 300)).join("\\n");
        """
        print(tell("WebDriver:ExecuteScript", ask)["value"])
finally:
    firefox.terminate()
    firefox.wait()
    shutil.rmtree(profile, ignore_errors=True)
PY

# The file exactly as the Guide has it, up to the closing brace.
policies() {
    cat <<'JSON'
{
  "policies": {
    "DisableTelemetry": true,
    "DisableFirefoxStudies": true,
    "DontCheckDefaultBrowser": true,
    "UserMessaging": {
      "SkipOnboarding": true,
      "ExtensionRecommendations": false,
      "FeatureRecommendations": false,
      "MoreFromMozilla": false
    },
    "FirefoxHome": {
      "SponsoredTopSites": false,
      "SponsoredStories": false
    },
    "FirefoxSuggest": {
      "SponsoredSuggestions": false
    },
    "AIControls": {
      "Default": { "Value": "blocked" },
      "Translations": { "Value": "available" }
    }
  }
}
JSON
}

config
section "Firefox as it comes"
# The long-term one, which installs with nothing else to decide.
sed -i '/^packages = \[/a\  "www-client/firefox-bin:esr",' bunny.toml
ANSWERS=$(yes_to_all) b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
if ! command -v firefox-bin >/dev/null; then
    fail "Firefox is installed" "it isn't, so the rest wasn't tested; the end of the switch is above"
    finish
fi
pass "Firefox is installed ($(firefox-bin --version 2>/dev/null))"
ask_firefox
expect "no policies yet" "policies inactive"
expect "it shows sponsored stories" "sponsored stories: true"
expect "it has the chatbot" "chatbot: true"

section "The Guide's file, put in place by bunny"
mkdir -p files
policies > files/firefox-policies.json
printf '\n[files]\n"%s" = "files/firefox-policies.json"\n' "$here" >> bunny.toml
b plan bunny.toml
expect "the plan's line in the Guide" "+ $here (new, from files/firefox-policies.json)"
ANSWERS=$(yes_to_all) b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
[ "$(stat -c '%U %a' "$here" 2>/dev/null)" = "root 644" ] \
    && pass "it's root's, and everyone can read it" \
    || fail "it's root's, and everyone can read it" "$(stat -c '%U %a' "$here" 2>&1)"
[ -r "$here" ] && pass "your user can read it, folders included" \
    || fail "your user can read it, folders included"
ask_firefox
expect "Firefox uses it" "policies active"
for one in DisableTelemetry DisableFirefoxStudies DontCheckDefaultBrowser \
    UserMessaging FirefoxHome FirefoxSuggest AIControls; do
    expect "it uses $one" "$one"
done
expect "no telemetry is kept" "telemetry kept: false"
expect "no sponsored stories" "sponsored stories: false"
expect "no chatbot" "chatbot: false"

section "A missing comma (failure case)"
policies | sed 's/"DisableTelemetry": true,/"DisableTelemetry": true/' > files/firefox-policies.json
ANSWERS=$(yes_to_all) b switch bunny.toml
status_is "the switch worked" 0
expect "it finished" "This system now matches"
ask_firefox
expect "Firefox ignores the whole file" "policies failed"
expect "and shows sponsored stories again" "sponsored stories: true"
policies > files/firefox-policies.json
ANSWERS=$(yes_to_all) b switch bunny.toml
expect "it finished" "This system now matches"
ask_firefox
expect "fixed: it's used again" "policies active"

look "Read the Guide's page: is every step clear?"
look "NOT TESTED here: the newest Firefox (tried by hand: 162), compiling www-client/firefox with -telemetry (hours)"
finish
