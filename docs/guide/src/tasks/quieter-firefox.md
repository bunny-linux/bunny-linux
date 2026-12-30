# Quieter Firefox: no telemetry, sponsors or AI buttons

*For anyone who has Firefox and wants less of what it does on its own.
Before this: [Choose your Firefox](firefox.md). After this: [Keep your own
system files in the config](files.md).*

**What you'll have at the end:** a Firefox that doesn't send Mozilla usage
data, doesn't show sponsored shortcuts and stories, and doesn't offer AI
features. It's kept in your config, so every computer you set up from it gets
the same Firefox.

Nothing is compiled, and it works for all of Gentoo's Firefoxes: the newest,
the long-term one, ready-made or compiled.

**How it works:** Firefox reads a small file, `policies.json`, every time it
starts. It's made for schools and companies that set up many computers, and
it works just as well for one. You keep the file next to your config, and
bunny puts it where Firefox looks.

## 1. Write the file

On your computer, in a terminal:

```sh
sudo mkdir -p /etc/bunny/files
```

```sh
sudo nano /etc/bunny/files/firefox-policies.json
```

(Or `doas` instead of `sudo`, if you chose doas at install.) Paste this:

```json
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
```

Save with Ctrl+O and Enter, close with Ctrl+X.

What each part does. Leave out any you don't want:

| Part | What changes |
|---|---|
| `DisableTelemetry` | No usage data goes to Mozilla. |
| `DisableFirefoxStudies` | Mozilla can't try experiments in your Firefox. |
| `DontCheckDefaultBrowser` | Firefox doesn't ask to be your default browser. |
| `UserMessaging` | No welcome tour, no tips about add-ons and features, no "More from Mozilla" page in Settings. |
| `FirefoxHome` | No sponsored shortcuts or stories on a new tab. Other stories stay. |
| `FirefoxSuggest` | No sponsored suggestions while you type in the address bar. |
| `AIControls` | AI features are off (the chatbot in the sidebar, link previews and the like). Translating pages stays: it happens on your own computer. |

> **Warning: the commas matter.** Every line inside a `{ }` ends with a comma,
> except the last one. With one mistake, Firefox ignores the **whole** file.
> Step 3 shows how to see that.

## 2. Tell bunny where it goes

Open your config:

```sh
sudo nano /etc/bunny/bunny.toml
```

Add this at the end. If there's a `[files]` part already, add only the second
line to it:

```toml
[files]
"/etc/firefox/policies/policies.json" = "files/firefox-policies.json"
```

Save and close, then:

```sh
bunny switch
```

The plan shows it as a new file:

```text
Files ([files] in bunny.toml):
  + /etc/firefox/policies/policies.json (new, from files/firefox-policies.json)
```

Press Enter. bunny makes the file belong to root: everyone can read it, only
an admin can change it.

## 3. Check it worked

Close Firefox completely, open it again, and type `about:policies` in the
address bar. Under **Active** you see each part from the table.

> **If you see an "Errors" page instead**, there's a mistake in the file, and
> nothing in it counts. The page names the line, like this:
>
> ```text
> Error parsing JSON file: SyntaxError: JSON.parse: expected ',' or '}' after property value in object at line 4 column 5 of the JSON data
> ```
>
> Look at that line **and the one above it**: usually a comma is missing. Fix
> your copy, `/etc/bunny/files/firefox-policies.json`, run `bunny switch`, and
> restart Firefox.

> **Settings says "Your browser is being managed by your organization"?**
> That's Firefox's message for anyone with this file. The organization is you.

## Undo it

`bunny rollback` right after the switch brings everything back as it was. To
do it by hand later, take the line out of `[files]`, run `bunny switch`, and
delete the file (bunny never deletes one of yours):

```sh
sudo rm /etc/firefox/policies/policies.json
```

Restart Firefox, and `about:policies` has nothing under Active. Firefox keeps
a few of the choices, like the sponsored shortcuts; those you turn back on in
its Settings.

## Compiled Firefox: leave the reporting out completely (optional)

Only for `www-client/firefox`, compiled on your computer. The file above
already stops the sending. This builds Firefox without that part and without
the crash reporter. **If you skip it, you lose very little**, and doing it
means compiling Firefox again, which takes hours.

In `bunny.toml`, add `-telemetry` to Firefox's `use` line. If there's a
`[pkg."www-client/firefox"]` part already, keep what's in it:

```toml
[pkg."www-client/firefox"]
use = ["-telemetry"]
```

Then `bunny switch`. The plan shows `www-client/firefox` with `-telemetry`.
`www-client/firefox-bin` doesn't have this flag: it's Mozilla's own build.

## What this can't do

- **Make Firefox completely silent.** It still asks Mozilla for new versions
  of your add-ons and for its lists of dangerous sites. You want those.
- **Block ads and trackers on websites.** That's an add-on's job, like
  uBlock Origin.
- **Reach a Firefox from [Flatpak](flatpak.md).** It runs in its own box and
  doesn't see this file.
- **Be different for each person.** It counts for everyone on the computer.
- **Set everything.** What one person wants (a theme, a `user.js`) is in your
  home folder, which bunny doesn't manage yet.

Every setting this file can have:
[Mozilla's list](https://firefox-admin-docs.mozilla.org/reference/policies/).
Gentoo's page: [Firefox, Policies](https://wiki.gentoo.org/wiki/Firefox).

*Last checked with bunny 0.3.0, Firefox 162 and the long-term 153.*
