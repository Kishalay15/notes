"""Run on an unlocked test phone with a Notey Review installation."""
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
    xml = shell('f=$(mktemp /data/local/tmp/notey.XXXXXX) || exit 1; uiautomator dump "$f" > /dev/null; cat "$f"; rm -f "$f"')
    tree = ET.fromstring(xml[:xml.index("</hierarchy>")+12])
    nodes = [n for n in tree.iter("node") if n.get("package") == pkg]
    return nodes

def find(label):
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

def type_text(value):
    time.sleep(1)
    focus()
    shell("input text "+value)
    time.sleep(.6)
    focus()
    if "mInputShown=true" in shell("dumpsys input_method | grep mInputShown"):
        shell("input keyevent BACK")
    time.sleep(.5)

def card_action(label):
    # Never touch another note, including pre-existing test data.
    for attempt in range(3):
        items=nodes()
        for card in reversed(items):
            labels=[n.get("text") for n in card.iter() if n.get("text")]
            if token not in labels or label not in labels or len(labels)>5:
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
print(shell(f"am start -W -n {pkg}/dev.notey.MainActivity"),flush=True)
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
touch("Checklist")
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
shell("input keyevent ENTER; input keyevent ENTER; "+"input keyevent ENTER; ".join(
    f"input text '{line}'; " for line in ["#%sHeading","after","-%saa","bb"]))
find("Heading")
find("after\n- aa\n- bb")
focus()
shell(f"am force-stop {pkg}")
print(shell(f"am start -W -n {pkg}/dev.notey.MainActivity"),flush=True)
find(token)
find("Tea")
touch("All Notes")
touch("Light")
touch("Dark")
touch("Backup")
touch("Close")
touch("Type a title or word...")
type_text(token)
find(token)
card_action("Trash")
items=nodes()
tap(next(i for i in items if i.get("text","").startswith("Trash (")))
find(token)
card_action("Restore Note")
find("Restored")
touch("All Notes")
touch(token)
find("Tea")
print("PASS",flush=True)
