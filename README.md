# Hulldown

Finds ships in raw satellite radar echoes, and shows which ones have no matching AIS broadcast.

Radar satellites see ships at night and through clouds. Large ships also have to broadcast who and where they are, over a system called AIS. Hulldown will take the echoes a satellite recorded, turn them into an image, find the ships in it, and check each one against those broadcasts. All of it is going to run in the browser.

It's being built in small steps, starting with the radar code in `crates/radar`.

The code was written with an AI assistant. MIT license.
