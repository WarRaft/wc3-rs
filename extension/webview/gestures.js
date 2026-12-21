// @ts-check
'use strict'

/**
 * The wheel and the trackpad over a view (World Editor's map, a model):
 * both come to a page as `wheel`, told apart here.
 *
 * - **Pinch**: a page gets it as a wheel with Ctrl, `deltaY` 100 times the
 *   logarithm of the scale: fingers apart are below 0, nearer, 1:1. Ctrl or
 *   Cmd held with a wheel or two fingers zooms too.
 * - **Two fingers** (trackpad, Magic Mouse) move by pixels; with Alt
 *   (Option) or Shift the view's other motion.
 * - **A mouse's wheel** turns by notches: `wheelDelta` a multiple of 120, on
 *   a Mac (turned slowly, a tenth of one) of 12. One gesture (its events
 *   less than `PAUSE` apart, a flick's inertia too) is one device: two
 *   fingers as soon as an event isn't a notch.
 *
 * The setting `wc3.view.scroll` (the page's `<meta name="wc3-scroll">`):
 * `auto` as above, `zoom` or `move` whatever the device. The trackpad's
 * rotation isn't given to pages.
 */
const Gestures = (() => {
    const PAUSE = 400
    /** The most of one event with Ctrl: a mouse's notch (100) isn't a pinch that long. */
    const PINCH = 20

    /** Tells two fingers (true) from a mouse's wheel (false), event by event. */
    function fingers(/** @type {number} */ notch) {
        let last = -Infinity
        let two = false
        return (/** @type {{deltaX: number, deltaY: number, deltaMode: number, wheelDeltaX: number, wheelDeltaY: number, timeStamp: number}} */ e) => {
            if (e.timeStamp - last > PAUSE) two = false
            last = e.timeStamp
            two ||= e.deltaMode === 0 && ((e.deltaX !== 0 && e.deltaY !== 0) || e.wheelDeltaX % notch !== 0 || e.wheelDeltaY % notch !== 0)
            return two
        }
    }

    /**
     * Listens over `view`: `zoom(k)` farther by e^k; `scroll(dx, dy, e)` two
     * fingers moved by so many pixels, as a drag of the mouse would be.
     */
    function listen(/** @type {HTMLElement} */ view, /** @type {{zoom: (k: number) => void, scroll: (dx: number, dy: number, e: WheelEvent) => void}} */ on) {
        const meta = document.querySelector('meta[name="wc3-scroll"]')
        const how = meta instanceof HTMLMetaElement ? meta.content : 'auto'
        const two = fingers(/Mac/.test(navigator.platform) ? 12 : 120)
        view.addEventListener('wheel', e => {
            e.preventDefault()
            if (e.ctrlKey || e.metaKey) return on.zoom(Math.max(-PINCH, Math.min(PINCH, e.deltaY)) * 0.01)
            const trackpad = two(/** @type {any} */ (e))
            if (how === 'move' || (how !== 'zoom' && trackpad)) return on.scroll(-e.deltaX, -e.deltaY, e)
            // (Shift turns a mouse's wheel sideways.)
            on.zoom((e.deltaY || e.deltaX) * 0.001)
        }, {passive: false})
    }

    return {listen}
})()
