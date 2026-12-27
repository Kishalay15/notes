"""Run on an unlocked test phone with a Notey Review installation."""
from datetime import date,timedelta
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from pathlib import Path

pkg = "dev.notey.prototype.review"
adb = str(Path.home() / "Android/sdk/platform-tools/adb")

def shell(command):
    return subprocess.check_output([adb, "-s", sys.argv[1], "shell", command],
                                   text=True, timeout=25)

def focus():
    if pkg + "/" not in shell("dumpsys window | grep mCurrentFocus"):
        raise RuntimeError("Notey is not foreground. Stopping.")

def nodes():
    time.sleep(0.65)
    focus()
    # While a window opens there is briefly nothing to read.
    for _ in range(4):
        xml = shell('f=$(mktemp /data/local/tmp/notey.XXXXXX) || exit 1; uiautomator dump "$f" > /dev/null; cat "$f"; rm -f "$f"')
        if "</hierarchy>" in xml:
            break
        time.sleep(0.5)
    tree = ET.fromstring(xml[:xml.index("</hierarchy>")+12])
    nodes = [n for n in tree.iter("node") if n.get("package") == pkg]
    return nodes

def find(label):
    # Slow devices can lag seconds behind what was typed.
    for _ in range(6):
        for item in nodes():
            if label in (item.get("text"),item.get("content-desc")):
                return item
    raise RuntimeError("Missing "+label)

def tap(item):
    x,y,r,b=map(int,re.findall(r"\d+",item.get("bounds")))
    focus()
    shell(f"input tap {(x+r)//2} {(y+b)//2}")

def touch(label):
    print("Checking",label,flush=True)
    tap(find(label))

def press(label):
    # A heading's text field shares its button's name.
    print("Checking",label,flush=True)
    tap(next(i for i in nodes() if i.get("content-desc")==label and i.get("class")!="android.widget.EditText"))
    if "mInputShown=true" not in shell("dumpsys input_method | grep mInputShown"):
        raise RuntimeError(label+" closed the keyboard")

def menu(label):
    # The menu leaves the focus in the note, so the usual dump misses it.
    press("More")
    time.sleep(1)
    xml = shell('f=$(mktemp /data/local/tmp/notey.XXXXXX) || exit 1; uiautomator dump --windows "$f" > /dev/null; cat "$f"; rm -f "$f"')
    tap(next(n for n in ET.fromstring(xml[xml.index("<"):xml.rindex(">")+1]).iter("node") if n.get("text")==label))

def is_on(label):
    return next(i for i in nodes() if i.get("content-desc")==label and i.get("checkable")=="true").get("checked")=="true"

def keys(value):
    # Android drops keys that wait over 10 seconds, which one long burst can reach on a slow device.
    for part in re.findall(r"(?:%s|.){1,8}",value):
        shell(f"input text '{part}'")

def type_text(value):
    time.sleep(1)
    focus()
    keys(value)
    # A slow device is still typing here, and closing the keyboard would drop the rest.
    seen=None
    while seen!=(seen:=[n.get("text") for n in nodes()]):
        pass
    if "mInputShown=true" in shell("dumpsys input_method | grep mInputShown"):
        shell("input keyevent BACK")
    time.sleep(.5)

def scroll_down():
    width,height=map(int,re.findall(r"\d+",nodes()[0].get("bounds"))[-2:])
    shell(f"input swipe {width//2} {height*6//10} {width//2} {height*3//10} 350")
    time.sleep(1)

def scroll_to(label):
    # How far down a line sits depends on the screen's height.
    for _ in range(6):
        if any(label in (i.get("text"),i.get("content-desc")) for i in nodes()):
            return
        scroll_down()

def relaunch():
    shell(f"am force-stop {pkg}")
    print(shell(f"am start -W -n {pkg}/dev.notey.MainActivity"),flush=True)

def rotated(action):
    # Puts the phone's own rotation settings back, even after a failure.
    keys=("accelerometer_rotation","user_rotation")
    before=[shell("settings get system "+k).strip() for k in keys]
    try:
        for key,value in zip(keys,("0","1")):
            shell(f"settings put system {key} {value}")
        time.sleep(2)
        action()
    finally:
        # Rotation first: a phone lying flat keeps whatever it shows when auto-rotate returns.
        for key,value in reversed(list(zip(keys,before))):
            shell(f"settings delete system {key}" if value=="null" else f"settings put system {key} {value}")
            time.sleep(2)

def card_action(label):
    # Never touch another note, including pre-existing test data.
    for attempt in range(3):
        items=nodes()
        for card in reversed(items):
            labels=[n.get("text") for n in card.iter() if n.get("text")]
            if token not in labels or label not in labels or len(labels)>6:
                continue
            action=next(n for n in card.iter() if n.get("text")==label)
            if "NoteyQA" in labels[0] and labels[0]==token:
                tap(action)
                return
        focus()
        width,height=map(int,re.findall(r"\d+",items[0].get("bounds"))[-2:])
        shell(f"input swipe {width//2} {height*8//10} {width//2} {height*3//10} 350")
    raise RuntimeError("Could not isolate the sample card")

token="NoteyQA"+str(time.time_ns())[-10:]
# An open menu or keyboard from before would catch the first taps.
relaunch()
find("All Notes")
if any(i.get("text")=="New Note" for i in nodes()):
    raise RuntimeError("New Note belongs in All Notes only")
touch("All Notes")
touch("New Note")
tap(next(i for i in nodes() if i.get("class")=="android.widget.EditText"))
type_text(token)
find(token)
touch("Note body")
type_text("Meeting")
find("Meeting")
touch("Undo")
touch("Redo")
find("Meeting")
print("Checking buttons",flush=True)
touch("Note body")
time.sleep(1)
shell("input keyevent KEYCODE_MOVE_END; input keyevent ENTER")
keys("milk")
press("Bullets")
find("Meeting\n\u2022 milk")
assert is_on("Bullets")
press("Bullets")
find("Meeting\nmilk")
press("Bold")
assert is_on("Bold")
keys("bb")
press("Bold")
keys("%sc")
find("Meeting\nmilkbb c")
menu("Dividing line")
time.sleep(1)
keys("end")
find("Meeting\nmilkbb c\n\n"+"\u2500"*24+"\nend")
vault=f"run-as {pkg} sh -c "
time.sleep(2)
name=shell(vault+f"'grep -l {token} files/vault/meta/*.json'").split()
saved=shell(vault+f"'cat files/vault/notes/{Path(name[0]).stem}.md'")
assert saved.strip()=="Meeting\nmilk**bb** c\n\n---\nend",saved
menu("Link")
find("Web address")
tap(next(i for i in nodes() if i.get("class")=="android.widget.EditText"))
keys("example.com")
tap(find("Save link"))
find("Meeting\nmilkbb c\n\n"+"\u2500"*24+"\nendhttps://example.com")
# One Undo takes back one button.
touch("Undo")
find("Meeting\nmilkbb c\n\n"+"\u2500"*24+"\nend")
shell("input keyevent ENTER")
press("Checklist")
type_text("Tea")
shell("input keyevent ENTER")
type_text("Milk")
find("Milk")
# Typing right after an undo must continue in the same item.
shell("input keyevent ENTER")
type_text("Egg")
touch("Undo")
touch("Redo")
type_text("s")
find("Eggs")
find("Tea")
find("Saved on this device")
# One burst, so keys arrive while lines are changing type.
for _ in range(2):
    shell("input keyevent ENTER")
    time.sleep(1)
shell("input keyevent ENTER; ".join(
    f"input text '{line}'; " for line in ["#%sHeading","after","-%saa","bb"]))
# Symbols never show, not even while typing. Two quick Enters may leave an empty item.
find("Heading\nafter\n\u2022 aa\n\u2022 bb")
print("Checking rotation",flush=True)
rotated(lambda: type_text("b"))
find("after\n\u2022 aa\n\u2022 bbb")
print("Checking formatting",flush=True)
shell("input keyevent ENTER")
time.sleep(1)
shell("input keyevent ENTER")
# Typed symbols are plain text.
keys("2*3*4%s_x_")
find("after\n\u2022 aa\n\u2022 bbb\n2*3*4 _x_")
touch("Heading")
find("after\n\u2022 aa\n\u2022 bbb\n2*3*4 _x_")
print("Checking emoji and leaving while saving",flush=True)
time.sleep(1)
shell(f"am force-stop {pkg}")
# adb cannot type emoji, so this adds one to the test's own note.
name=shell(vault+f"'grep -l {token} files/vault/meta/*.json'").split()
assert len(name)==1,name
note="files/vault/notes/"+Path(name[0]).stem+".md"
shell(vault+f"'printf \"\\n- [ ] \\360\\237\\232\\200 go\" >> {note}'")
relaunch()
scroll_to("\U0001f680 go")
# The checkbox shares this name, so pick the text field.
find("\U0001f680 go")
tap(next(i for i in nodes() if i.get("text")=="\U0001f680 go" and i.get("class")=="android.widget.EditText"))
time.sleep(1)
shell("input keyevent KEYCODE_MOVE_END; input text x; input keyevent ENTER; input text last")
# Also proves the new item scrolled into view above the keyboard.
find("last")
# Leave right after a change, before the delayed save is due.
box=next(i for i in nodes() if i.get("content-desc")=="last" and i.get("checkable")=="true")
x,y,r,b=map(int,re.findall(r"\d+",box.get("bounds")))
shell(f"input tap {(x+r)//2} {(y+b)//2}; input keyevent BACK; input keyevent BACK")
time.sleep(1)
relaunch()
find(token)
find("Tea")
scroll_to("last")
find("\U0001f680 gox")
find("last")
assert any(i.get("content-desc")=="last" and i.get("checked")=="true" for i in nodes()),"Leaving lost the last change"
touch("All Notes")
# The app starts in the phone's theme, so switch to the other one and back.
themes=["Light","Dark"]
if not any(i.get("text")=="Light" for i in nodes()):
    themes.reverse()
for theme in themes:
    touch(theme)
touch("Backup")
touch("Close")
touch("Type a title, word or date...")
type_text(token)
find(token)
card_action("Trash")
touch("Undo")
find("Restored")
card_action("Trash")
items=nodes()
tap(next(i for i in items if i.get("text","").startswith("Trash (")))
find(token)
card_action("Restore Note")
find("Restored")
touch("All Notes")
touch(token)
find("Tea")
print("Checking the diary date",flush=True)
today=date.fromisoformat(shell("date +%F").strip())
past=today-timedelta(days=1)
label=lambda day: f"{day:%a}, {day.day} {day:%b %Y}"
def pick_past():
    time.sleep(1)
    if past.month!=today.month:
        touch("Change to previous month")
        time.sleep(1)
    tap(next(i for i in nodes() if wanted<=set(re.findall(r"\w+",(i.get("text") or "")+" "+(i.get("content-desc") or "")))))
# The calendar names days in the phone's own order, such as "Thursday, 24 December 2026".
wanted={f"{past:%A}",str(past.day),f"{past:%B}",str(past.year)}
touch(label(today))
pick_past()
touch("Set date")
find(label(past))
relaunch()
find(label(past))
touch("All Notes")
touch("Type a title, word or date...")
type_text("yesterday")
find(token)
relaunch()
touch("All Notes")
touch("Find notes by date")
pick_past()
touch("Find notes")
find(label(past).split(", ")[1])
find(token)
print("Checking the title after typing on the screen keyboard",flush=True)
touch("New Note")
touch("Note body")
time.sleep(1)
width,height=map(int,re.findall(r"\d+",shell("wm size").splitlines()[-1]))
# Only real key taps leave an unfinished word behind, unlike type_text.
for x in (.2,.3,.4):
    focus()
    shell(f"input tap {int(width*x)} {int(height*.785)}")
    time.sleep(.3)
time.sleep(1)
if not any(i.get("text") and i.get("focused")=="true" for i in nodes()):
    raise RuntimeError("The screen keyboard typed nothing")
# On short screens the title has scrolled away, and one just out of view is still listed.
for _ in range(5):
    title=next((i for i in nodes() if i.get("content-desc")=="Note title"),None)
    if title is not None:
        _,top,_,bottom=map(int,re.findall(r"\d+",title.get("bounds")))
        if bottom-top>60:
            break
    shell(f"input swipe {width//2} {height*22//100} {width//2} {height*34//100} 300")
touch("Note title")
time.sleep(1)
type_text("Later title")
find("Later title")
print("Checking the screen keyboard inside bold text",flush=True)
time.sleep(1)
shell(f"am force-stop {pkg}")
# Earlier runs leave notes with this title too.
name=shell(vault+"'ls -t $(grep -l Later.title files/vault/meta/*.json)'").split()
note="files/vault/notes/"+Path(name[0]).stem+".md"
shell(vault+f"'printf \"so **bold**\" > {note}'")
relaunch()
find("so bold")
touch("Note body")
time.sleep(1)
shell("input keyevent KEYCODE_MOVE_END")
def screen_keys():
    for x in (.2,.3,.4):
        focus()
        shell(f"input tap {int(width*x)} {int(height*.785)}")
        time.sleep(.3)
    time.sleep(2)
screen_keys()
shown=next(i.get("text") for i in nodes() if i.get("focused")=="true" and i.get("text"))
saved=shell(vault+f"'cat {note}'")
assert len(shown)>7 and shown.startswith("so bold") and saved.strip()=="so **"+shown[3:]+"**",(shown,saved)
print("PASS",flush=True)
