# Prior art review: motion-based and screen-to-camera codes

**What this review is.** A literature and product review, done by searching the
public web on 2026-12-16 and reading the sources listed below. **It is not a
patent search.** No patent database (Espacenet, USPTO full-text, WIPO) was
queried systematically, no legal opinion was obtained, and nothing here
establishes that any of our designs is new. One relevant patent *application*
surfaced in a normal web search and is listed because hiding it would be
dishonest; that is not a search.

## What already exists

**Screen-to-camera and optical camera communication (OCC).** A mature research
field with several surveys: optical camera communications surveys covering use
cases, modulation and challenges ([survey](https://doi.org/10.1016/j.phycom.2019.100900),
[IET survey](https://digital-library.theiet.org/doi/pdf/10.1049/iet-opt.2014.0151),
[design survey](https://www.sciencedirect.com/science/article/abs/pii/S0923596517300188)),
smartphone-based OCC reviews, and "display field communication" for
screen–camera data exchange ([MDPI](https://www.mdpi.com/2304-6732/11/11/1000)).
Everything we do on a screen–camera link sits inside this field. Overlap with
all three of our designs: **the problem, the channel and the metric
(bits/second over a screen–camera link) are the same**.

**Streaming / animated codes.** Sending a file as a sequence of codes on a
screen and reading it with a camera is a solved product: streaming QR codes have
their own survey ([IEEE Access](https://doi.org/10.1109/access.2024.3461970)),
animated-QR file transfer exists as open tooling and tutorials
([Dynamsoft](https://www.dynamsoft.com/codepool/transfer-data-with-animated-qr-codes.html),
[AirQR](https://lucas.pgnrd.fr/en/blog/airqr),
[Visfer paper](https://www.cs.au.dk/~elm/pdf/visfer.pdf)), and reliable recovery
over such a link has been published ([RescQR](https://ieeexplore.ieee.org/document/10128721)).
Overlap: our **Design A** is a sequential code with per-frame payload and a
frame counter — mechanically the same family as animated QR, with the payload
moved from squares to orbiting carriers. Anyone claiming "we invented sending
data as a sequence of images" would be wrong.

**Imperceptible and flicker-free screen–camera communication.** Hiding data in
the screen's content at rates the eye does not notice is an active area
(e.g. SunBox, which uses ambient light modulation,
[PDF](https://www.st.ewi.tudelft.nl/~marco/files/2021_Ubicomp_Chavez_CameraReady.pdf)).
Overlap: our **Design C** is exactly this family — temporal modulation read out
by a rolling shutter — and it is where the "flicker-free" requirement collides
with our four-level pulse train.

**Rolling-shutter optical camera communication.** The mechanism our Design C
uses is well documented: rolling-shutter patterning demodulation
([Optics Express](https://doi.org/10.1364/oe.25.024362)), transition-based
decoding for rolling-shutter OCC
([COPP](https://www.coppjournal.org/journal/view.html?uid=1201)), derivative-based
robust demodulation ([ZEROES, MDPI](https://www.mdpi.com/2304-6732/11/10/949)),
PAM4 rolling-shutter demodulation with neural networks
([Optics Express](https://doi.org/10.1364/oe.430625)), simulation of rolling
shutter acquisition ([IEEE](https://doi.org/10.1109/contel.2019.8848549)), and
parametric measurement of rolling-shutter characteristics
([Applied Optics](https://doi.org/10.1364/ao.468009)). Overlap with Design C:
**essentially total**. Design C is not new; it is a straightforward OCC link with
a screen instead of an LED.

**Visible-light communication with LEDs.** The LED/VLC line is older and broader
than OCC (Barcolits is one recent barcode-flavoured example,
[IEEE](https://ieeexplore.ieee.org/document/9779172)). Any claim that "data can
be carried by light modulation" is pre-empted by decades of work.

**Motion-based fiducials, animated markers and marker transformation.** This is
the closest area to Design B. Event-camera work explicitly exploits *motion* as
the carrier ("Motion-Aware Optical Camera Communication with Event Cameras",
[IEEE RA-L](https://doi.org/10.1109/lra.2024.3517292), [arXiv](https://arxiv.org/html/2412.00816)),
event-based marker surveys exist ([arXiv](https://doi.org/10.48550/arxiv.2504.20736)),
projected invisible tags use changing patterns for localisation
([arXiv](https://doi.org/10.48550/arxiv.2203.00356)), and there are versatile
visual fiducial systems with time-varying elements
([TU Wien](http://strands.acin.tuwien.ac.at/publications/y4/lightbody_sac_2017.pdf)).
Critically, a **US patent application** describes "embedding and retrieving
information through marker transformation"
([US 2017/0061186 A1](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/20170061186)).
Overlap with Design B: **substantial** — encoding data by transforming a marker
between states is the same idea, and our variant (a dictionary of topologies plus
a morph fraction) is a refinement, not a new principle.

## What would actually be different in ours

Only two things look defensible as *engineering* differences, and both need
testing before anyone calls them advantages:

1. **A single symbol that is simultaneously the aesthetic object and the
   transport.** Designs A and B put the payload in the geometry of a mark that a
   person is meant to watch, with the sync carried by the same outline that gives
   the homography. Most published OCC work optimises a link and does not care how
   it looks; most animated-QR work does not care either. Whether "looks alive and
   still decodes" is a *technical* contribution or only a design choice is an
   open question, and it should be answered with measurements (decode rate under
   hand-held capture), not with words.
2. **Differential phase across frames with radius-keyed carrier identity**
   (Design A). Keying each carrier by a distinct orbit radius removes the data
   association problem that plagues multi-carrier tracking, and differential phase
   removes absolute-exposure dependence. We have not found this exact combination
   described, but absence of evidence in a web search is not evidence of absence.

Everything else — sequential codes, screen–camera links, rolling-shutter
modulation, motion-carrying markers — is prior art, and our documents should say
so.

## What was not done

- No systematic patent search (no Espacenet/USPTO/WIPO query, no classification
  search, no examiner-style report).
- No freedom-to-operate analysis.
- No trademark search for "NAYR" or "NAYR-MOTION-1".
- No check of standards bodies (ISO/IEC JTC 1/SC 31 for barcodes, ITU-T for VLC).
- No reading of the full text of the US application cited above; only its title
  and abstract as surfaced by search.

Until those are done, the correct statement in any public material is: "we
believe parts of this design are uncommon in the published literature; we have
not established novelty."
