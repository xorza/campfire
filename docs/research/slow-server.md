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
