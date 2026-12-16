#!/usr/bin/env bash
# Guided fan test. Whatever happens (even Ctrl+C), the fans go back
# to automatic at the end.
set -u

HW=""
for d in /sys/class/hwmon/hwmon*; do
    [[ $(cat "$d/name") == acer ]] && HW=$d
done
[[ -n $HW ]] || { echo "Acer sensors not found."; exit 1; }
[[ -e $HW/pwm1 ]] || { echo "No pwm1 file, so fan control is off. Did ./load.sh work?"; exit 1; }

# Write a value to a file as root, and say clearly if it fails.
w() { echo "$2" | sudo tee "$HW/$1" >/dev/null 2>&1 || echo "  ✗ could not write $2 to $1"; }

restore() {
    echo
    echo "== Putting both fans back to automatic"
    w pwm1_enable 2
    w pwm2_enable 2
    echo "  pwm1_enable=$(cat "$HW/pwm1_enable" 2>/dev/null)  pwm2_enable=$(cat "$HW/pwm2_enable" 2>/dev/null)  (2 = auto)"
}
trap restore EXIT
trap 'exit 130' INT TERM

show() {
    echo "  Fan 1: $(cat "$HW/fan1_input") RPM | Fan 2: $(cat "$HW/fan2_input") RPM | Temps: $(($(cat "$HW/temp1_input")/1000))°C $(($(cat "$HW/temp2_input")/1000))°C $(($(cat "$HW/temp3_input")/1000))°C"
    echo "  pwm1=$(cat "$HW/pwm1" 2>/dev/null) pwm2=$(cat "$HW/pwm2" 2>/dev/null) (0-255)"
}

sudo -v

echo "== Before the test (enable: 2=auto, 1=custom, 0=max)"
echo "  pwm1_enable=$(cat "$HW/pwm1_enable") pwm2_enable=$(cat "$HW/pwm2_enable")"
show

echo
echo "== Test 1: both fans at MAX for 8 seconds (should get loud)"
w pwm1_enable 0; w pwm2_enable 0
sleep 8; show

echo
echo "== Test 2: both fans at 50% for 10 seconds"
w pwm1_enable 1; w pwm2_enable 1
w pwm1 128; w pwm2 128
sleep 10; show

echo
echo "== Test 3: both fans at 30% for 10 seconds (should be quieter)"
w pwm1 77; w pwm2 77
sleep 10; show

echo
echo "== Test 4: fan 1 at 100%, fan 2 at 30% (tells us which fan is which)"
w pwm1 255; w pwm2 77
sleep 10; show
echo "  Listen: which side of the laptop is louder, left or right?"
