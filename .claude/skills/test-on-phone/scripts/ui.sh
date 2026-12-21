# Helpers for driving the death-dice app over adb. Source it:  SP=<scratch dir> . ui.sh
#   dump        print the screen's text, input fields and bounds (from uiautomator)
#   tap TEXT    tap the centre of the first element whose text or description contains TEXT
#               (run dump first: tap reads the last dump)
#   shot NAME   screenshot to $SP/NAME.png (then Read it to look)
# DEV picks the device: emulator-5554 by default, or the phone's ip:port.
ADB=/mnt/c/Users/nickd/AppData/Local/Android/Sdk/platform-tools/adb.exe
S="-s ${DEV:-emulator-5554}"
: "${SP:?set SP to a scratch directory}"
dump() { "$ADB" $S shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; "$ADB" $S shell cat /sdcard/ui.xml | tr -d '\r' > $SP/ui.xml; python3 - "$SP/ui.xml" <<'PY'
import re,sys
x=open(sys.argv[1]).read()
for m in re.finditer(r'<node [^>]*>', x):
    n=m.group(0)
    g=lambda k: (re.search(k+r'="([^"]*)"', n) or [None,''])[1]
    t=g('text') or g('content-desc')
    if t or g('class').endswith('EditText'): print(repr(t.replace('&#10;',' | ')), g('class').split('.')[-1], g('bounds'), 'clickable' if g('clickable')=='true' else '')
PY
}
tap() { python3 - "$SP/ui.xml" "$1" <<'PY' | { read x y; [ -n "$x" ] && "$ADB" $S shell input tap $x $y && echo "tapped $x,$y"; }
import re,sys
x=open(sys.argv[1]).read()
for m in re.finditer(r'<node [^>]*>', x):
    n=m.group(0)
    t=(re.search(r'text="([^"]*)"',n)[1]+' '+re.search(r'content-desc="([^"]*)"',n)[1])
    if sys.argv[2] in t:
        a,b,c,d=map(int,re.findall(r'\d+',re.search(r'bounds="([^"]*)"',n)[1])); print((a+c)//2,(b+d)//2); break
PY
}
shot() { "$ADB" $S exec-out screencap -p > $SP/${1:-shot}.png; }
