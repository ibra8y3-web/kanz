# NAYR Web — the browser build

Two pages, one engine, no server and no network:

- **`index.html`** — type text, get a live frame sequence, play/pause, speed, full screen.
- **`scan.html`** — read frames with the device camera, reassemble the message, copy it.

The engine is the same Rust code as the app and the SDK, compiled to WebAssembly
(`nayr-wasm.js` holds it embedded as base64, so the page needs no extra fetch).

## Open it

Simplest (generation page works straight from disk):

    open index.html

For the camera page the browser requires a secure origin, so serve it on
localhost — still no internet, no backend:

    ./start.sh            # python3 -m http.server on 127.0.0.1:8000
    # then open http://localhost:8000/scan.html

Put the laptop on `index.html` and the phone on `http://<laptop-ip>:8000/scan.html`
if you want to test laptop screen → phone camera. (Same network, no internet
needed; `start.sh` binds to 127.0.0.1 by default, use `./start.sh` then
`python3 -m http.server 8000 --bind 0.0.0.0` in this folder for the phone.)

## Test it headlessly

    node test.mjs          # prints WEB BUILD OK

The test drives the exact modules the pages import: shared vectors, multi-frame
receiver, optical round trip, engine self-test.
