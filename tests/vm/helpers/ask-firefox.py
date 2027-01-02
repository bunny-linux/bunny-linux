# A helper for the VM tests that ask Firefox itself which policies it uses
# (quieter-firefox.sh). A test gets this file with
#   # needs: file tests/vm/helpers/ask-firefox.py
# near its top, and runs it with `python3 "$HOME/ask-firefox.py"`.
#
# It starts Firefox with a new profile and no window, asks through Firefox's
# own remote control (Marionette), and prints what it said.
import json, os, shutil, socket, subprocess, sys, tempfile, time

# How many seconds Firefox gets to open its door, and then for each answer.
# The VMs share the test machine, so a start that takes 5 seconds on a quiet
# day can take minutes (January 2, 2027: 60 seconds wasn't enough).
WAIT = int(os.environ.get("FIREFOX_WAIT", "300"))

profile = tempfile.mkdtemp()
env = dict(os.environ, HOME=profile, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS="1")
log = open(os.path.join(profile, "firefox.log"), "w+")
firefox = subprocess.Popen(
    ["firefox-bin", "--headless", "--marionette", "--profile", profile],
    env=env, stdout=log, stderr=log)
try:
    for _ in range(WAIT):
        try:
            conn = socket.create_connection(("127.0.0.1", 2828), 2)
            break
        except OSError:
            time.sleep(1)
    else:
        raise TimeoutError
    conn.settimeout(WAIT)

    def receive(most):
        # Nothing at all means the other end closed.
        return conn.recv(most) or sys.exit("Firefox stopped before it answered")

    def read():
        size = b""
        while (c := receive(1)) != b":":
            size += c
        data = b""
        while len(data) < int(size):
            data += receive(int(size) - len(data))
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
except TimeoutError:
    # One line that says it, and what may explain it: not a wrong answer.
    print(f"Firefox didn't answer within {WAIT} seconds"
          f" (the VM's load: {os.getloadavg()[0]:.0f}, processors: {os.cpu_count()})")
    log.seek(0)
    for line in log.readlines()[-5:]:
        print("Firefox said: " + line.strip()[:200])
finally:
    # Never leave it running: the next one would be asked in its place.
    firefox.terminate()
    try:
        firefox.wait(30)
    except subprocess.TimeoutExpired:
        firefox.kill()
        firefox.wait()
    shutil.rmtree(profile, ignore_errors=True)
