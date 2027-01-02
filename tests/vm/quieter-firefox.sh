#!/bin/sh
# The Guide's "Quieter Firefox": the policies file kept with the config, put
# in place by bunny, and really used by Firefox (asked through its own
# remote control, with no window). Uses the ready-made package, so nothing
# big is compiled.
# needs: file tests/vm/helpers/ask-firefox.py
# shellcheck disable=SC2154 # $out and $code come from lib.sh
. "$HOME/lib.sh"

here=/etc/firefox/policies/policies.json
yes_to_all() { printf 'y\ny\ny\ny\ny\ny\ny\ny\n'; }

# What Firefox itself says: "active", "inactive" or "failed", the policies it
# uses, and three settings they change. Or, after 5 minutes, that it didn't
# answer.
ask_firefox() {
    out=$(timeout 900 python3 "$HOME/ask-firefox.py" 2>&1)
    printf '%s\n' "$out" | sed 's/^/      | /'
}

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
