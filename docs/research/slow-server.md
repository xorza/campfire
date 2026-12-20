# A server behind its pace

What a local client's link and timelines do when its own server runs fewer ticks than its pace asks. Measured on 2026-12-20 with a local `MD_USA01` match on a high-end laptop CPU, its server's mode slowed by a 25 ms sleep in each tick for the measurement, at quadruple speed, 120 ticks a second asked, read from the client's vitals one sample a second.

## Before the ACK held its gap

- **The server ran 28 to 39 ticks a second.** Each server frame ran up to 9 ticks of 25 ms, and accepted the client's packets only at its start.
- **The client's probe timeout fired within each server frame.** The smoothed RTT stood at 0.2 to 1.3 ms, as each ACK's delay of 25 ms or more is taken off its sample or gives none, so the probe timeout was some 26 ms: 12 to 15 probes a second.
- **Each probe called the client's held packets lost.** The server's IO thread accepted the probe's Ping as it opened it and acknowledged it 25 ms later, above the payloads its frame still held, so the client called 15 to 17 packets a second lost, by the packet threshold or the time threshold of 9/8 of that RTT.
- **The losses resent and shrank.** The client resent 1,100 to 1,500 messages a second of the mutations' acknowledgements, its window stood at its least, 2,400 bytes, and it held 40 to 43 of its 60 frames.

## With it

- **No loss.** The client probed 7 to 11 times a second, lost none and resent none, and its window stood at 12,000 bytes.
- **The client still holds.** The server ran 27 to 43 ticks a second, and the client held 81 to 92 of its 120 frames a second, each held at its rollback window past the server's newest packet ([A client predicts no further than its rollback window](../design/11-net-stack/time.md)); its sim advanced 1 or 2 ticks a frame, and 11 once.

## With the pace at the rate the server sustains

- **The slowed server ran a tick a frame.** At quadruple speed its pace fell to 23 Hz, and the client ran 23 ticks a second, one a frame, sent 23 packets a second, lost, resent and held none, and its timeline neither stepped nor slewed.
- **A run of the unslowed server played 3,000 ticks in 24.6 s,** 122 a second, from the match's start: the client ran 132 to 165 ticks a second over its last 8 seconds, at most 9 in a frame once, with no hold and no loss. At quadruple speed the same run takes 25 s, so `MD_USA01`'s server, which sustains some 165 Hz past its start, gains a run little.

## With every client at its server's rate

Measured on 2026-12-20 once each server told its clients its rate, and a local client took it by that message too.

- **The local client followed its server's message.** With the same 25 ms sleep at quadruple speed, the client ran 23 ticks a second, at most one a frame, and held, stepped and slewed none.
- **The LAN check's bots followed a slowed dedicated server.** With a 50 ms sleep in each of its mode's ticks, the check passed in 85 s, against 28 s unslowed: each bot held no frame and ran a tick a frame at most; in its first sample, as the server's rate fell from the session's 30 Hz, a bot's timeline slewed 72 to 91 times and stepped twice, and in its later samples slewed once or none.

## The practice

- **Age of Empires runs at the rate its slowest machine sustains.** Read on 2026-12-20 from Bettner and Terrano's [1500 Archers on a 28.8](https://www.gamedeveloper.com/programming/1500-archers-on-a-28-8-network-programming-in-age-of-empires-and-beyond), Speed Control: "Each client calculated a frame rate that it thought could be consistently maintained", sent it with its turn's end, and the host would "send out a new frame rate and communications turn length to be used"; a turn "was divided up into the number of simulation frames that on average could be done by the slowest machine in that period", as "the game can really only run as fast as the slowest machine can process the communications".
