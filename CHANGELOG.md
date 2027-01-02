# Changelog

## 1.0.0 - January 2, 2027

The first release. `Hulldown.html` is the whole app in one file: download it and open it with a double click, no internet needed. The other files are the terminal version for Linux, Windows and macOS.

**What it does**

- Turns raw satellite radar echoes into an image, on the processor and on the graphics card.
- Finds the ships in it, moves the ones under way back to where they were, and matches them to AIS reports.
- Comes with three real passes and a simulated harbor, and opens other CPHD recordings.

**How well it does**

- Matched 119 of the 120 moving ships it found to the right report in simulated harbors. Taking the nearest position gets 66.
- Matched 26 of 48 ships on 20 real recordings it had never seen, and 5 of the 6 over 100 m.
- Forms the image thousands of times faster than the exact sum.

**Known problems**

- Misses many boats under 30 m, and ships tied to a pier.
- Can't tell a false find from a boat that doesn't broadcast.
