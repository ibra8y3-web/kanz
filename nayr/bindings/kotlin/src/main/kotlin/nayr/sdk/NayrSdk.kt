package nayr.sdk

/**
 * NAYR SDK for Kotlin (JVM and Android).
 *
 * The engine itself is native: `libnayr_jni.so` is built from the same Rust
 * crates as the C and WebAssembly libraries, so a frame produced on Android is
 * byte-identical to one produced in a browser or in C. Nothing here
 * re-implements the protocol; every call goes straight to the engine.
 *
 * Usage:
 * ```
 * val frame = Nayr.encodeText("hello")          // one NAYR/1 frame
 * val text  = Nayr.decodeFrame(frame)           // verified payload
 * val seq   = Nayr.encodeSequence(longText)     // multi-frame transfer
 * ```
 */
object Nayr {
    /** Library name that must be on java.library.path (JVM) or in jniLibs (Android). */
    const val LIBRARY = "nayr_jni"

    /** True once the native library loaded successfully. */
    val isLoaded: Boolean = try {
        System.loadLibrary(LIBRARY)
        true
    } catch (t: Throwable) {
        false
    }

    private fun requireLoaded() {
        if (!isLoaded) {
            throw NayrException(
                "native library '$LIBRARY' is not loaded; on the JVM pass " +
                    "-Djava.library.path=<repo>/target/release, on Android keep jniLibs/<abi>/lib$LIBRARY.so",
            )
        }
    }

    /** ABI version of the native library. */
    fun abiVersion(): Int = NayrNative.abiVersion()

    fun version(): String = NayrNative.version()

    /** Engines compiled into the native library, in load order. */
    fun engines(): List<String> = NayrNative.engines().split(' ').filter { it.isNotEmpty() }

    /** Largest text payload that fits a single frame of the default profile. */
    fun maxTextBytes(): Int = NayrNative.maxTextBytes()

    /** Content types a NAYR payload can declare. */
    enum class ContentType(val code: Int) {
        TEXT(1), BINARY(2), JSON(3), FILE(4), URI(5), VCARD(6), TICKET(7);

        companion object {
            fun of(code: Int): ContentType = entries.firstOrNull { it.code == code } ?: BINARY
        }
    }

    /** What a decoded symbol carries: bytes, their type, and an optional label. */
    data class Payload(val type: ContentType, val label: String?, val data: ByteArray) {
        fun asText(): String? = if (type == ContentType.BINARY || type == ContentType.FILE) {
            null
        } else {
            String(data, Charsets.UTF_8)
        }

        override fun equals(other: Any?): Boolean =
            other is Payload && other.type == type && other.label == label && other.data.contentEquals(data)

        override fun hashCode(): Int = (type.hashCode() * 31 + (label?.hashCode() ?: 0)) * 31 + data.contentHashCode()
    }

    /** Bytes in: one symbol out. The call an integrating app makes. */
    fun encodePayload(type: ContentType, label: String?, data: ByteArray): ByteArray =
        NayrNative.encodePayload(type.code, label ?: "", data)

    /** One symbol in: bytes, content type and label out. */
    fun decodePayload(frame: ByteArray): Payload {
        val raw = NayrNative.decodePayload(frame)
        if (raw.size < 8) throw NayrException("decoded payload is truncated")
        fun u32(o: Int) = ((raw[o].toInt() and 0xFF) shl 24) or ((raw[o + 1].toInt() and 0xFF) shl 16) or
            ((raw[o + 2].toInt() and 0xFF) shl 8) or (raw[o + 3].toInt() and 0xFF)
        val type = u32(0)
        val labelLen = u32(4)
        val label = if (labelLen > 0) String(raw, 8, labelLen, Charsets.UTF_8) else null
        val start = 8 + labelLen
        return Payload(ContentType.of(type), label, raw.copyOfRange(start, raw.size))
    }

    /** UTF-8 text to one NAYR/1 frame. */
    fun encodeText(text: String): ByteArray = NayrNative.encodeText(text)

    /** One frame back to text. Throws [NayrException] on corruption or tampering. */
    fun decodeFrame(frame: ByteArray): String = NayrNative.decodeFrame(frame)

    /** Text to as many frames as it needs, each prefixed with a 4-byte length. */
    fun encodeSequence(text: String): EncodedSequence {
        val buffer = NayrNative.encodeSequence(text)
        return EncodedSequence(buffer, countFrames(buffer))
    }

    /** Reassemble a sequence. Throws if a frame is missing. */
    fun decodeSequence(sequence: EncodedSequence): String =
        NayrNative.decodeSequence(sequence.buffer, sequence.frameCount)

    /** Split a length-prefixed buffer into its frames. */
    fun frames(buffer: ByteArray): List<ByteArray> {
        val out = ArrayList<ByteArray>()
        var off = 0
        while (off + 4 <= buffer.size) {
            val len = ((buffer[off].toInt() and 0xFF) shl 24) or
                ((buffer[off + 1].toInt() and 0xFF) shl 16) or
                ((buffer[off + 2].toInt() and 0xFF) shl 8) or
                (buffer[off + 3].toInt() and 0xFF)
            off += 4
            if (off + len > buffer.size) break
            out.add(buffer.copyOfRange(off, off + len))
            off += len
        }
        return out
    }

    private fun countFrames(buffer: ByteArray): Int = frames(buffer).size

    /** Frame to grayscale pixels (8 bits per pixel, row major). */
    fun renderGray(frame: ByteArray, width: Int): GrayImage {
        val raw = NayrNative.renderGray(frame, width)
        if (raw.size < 8) throw NayrException("render returned no pixels")
        val w = ((raw[0].toInt() and 0xFF) shl 24) or ((raw[1].toInt() and 0xFF) shl 16) or
            ((raw[2].toInt() and 0xFF) shl 8) or (raw[3].toInt() and 0xFF)
        val h = ((raw[4].toInt() and 0xFF) shl 24) or ((raw[5].toInt() and 0xFF) shl 16) or
            ((raw[6].toInt() and 0xFF) shl 8) or (raw[7].toInt() and 0xFF)
        return GrayImage(w, h, raw.copyOfRange(8, raw.size))
    }

    /** Grayscale pixels back to frame bytes: the full optical decode path. */
    fun decodeGray(pixels: ByteArray, width: Int, height: Int): ByteArray =
        NayrNative.decodeGray(pixels, width, height)

    /** text -> frame -> image -> frame -> text, inside the engine. */
    fun opticalRoundtrip(text: String): String = NayrNative.opticalRoundtrip(text)

    // ---- NAYR-MOTION-1 ---------------------------------------------------

    /** Pack a payload into a motion stream (two bytes per frame). */
    fun motionStream(type: ContentType, label: String?, data: ByteArray): ByteArray =
        NayrNative.motionEncodeStream(type.code, label ?: "", data)

    /** Plays a motion stream: renders one frame at a time for the screen. */
    class MotionPlayer(val stream: ByteArray) {
        val frameCount: Int = NayrNative.motionFrameCount(stream)

        fun render(index: Int, size: Int): GrayImage {
            val raw = NayrNative.motionRenderFrame(stream, index % frameCount, size)
            if (raw.size < 8) throw NayrException("motion frame is empty")
            fun u32(o: Int) = ((raw[o].toInt() and 0xFF) shl 24) or ((raw[o + 1].toInt() and 0xFF) shl 16) or
                ((raw[o + 2].toInt() and 0xFF) shl 8) or (raw[o + 3].toInt() and 0xFF)
            return GrayImage(u32(0), u32(4), raw.copyOfRange(8, raw.size))
        }
    }

    /** Accumulates motion frames from the camera until the message is whole. */
    class MotionReceiver : AutoCloseable {
        private var handle: Long = NayrNative.motionReaderNew()

        /** True when the message is complete. A native failure is reported, not swallowed. */
        fun accept(pixels: ByteArray, width: Int, height: Int): Boolean {
            if (handle == 0L) throw NayrException("motion reader is closed")
            if (pixels.isEmpty() || width <= 0 || height <= 0) {
                throw NayrException("motion frame is empty: ${width}x$height, ${pixels.size} bytes")
            }
            return when (val r = NayrNative.motionReaderAccept(handle, pixels, width, height)) {
                2 -> true
                0, 1 -> false
                else -> throw NayrException("native motion reader refused the frame (code $r)")
            }
        }

        fun progress(): Pair<Int, Int> {
            val parts = (NayrNative.motionReaderProgress(handle) ?: "0|0").split('|')
            return (parts.getOrNull(0)?.toIntOrNull() ?: 0) to (parts.getOrNull(1)?.toIntOrNull() ?: 0)
        }

        fun finish(): Payload {
            val raw = NayrNative.motionReaderFinish(handle)
                ?: throw NayrException("motion stream is incomplete: the native reader returned no data")
            if (raw.size < 2) throw NayrException("motion stream is incomplete")
            val type = raw[0].toInt() and 0xFF
            val labelLen = raw[1].toInt() and 0xFF
            val label = if (labelLen > 0) String(raw, 2, labelLen, Charsets.UTF_8) else null
            val start = 2 + labelLen
            return Payload(ContentType.of(type), label, raw.copyOfRange(start, raw.size))
        }

        override fun close() {
            if (handle != 0L) {
                NayrNative.motionReaderFree(handle)
                handle = 0
            }
        }
    }

    // ---- NAYR-EMBLEM-1 ---------------------------------------------------

    /** Bytes one emblem carries at this image side. */
    fun emblemCapacity(size: Int): Int = NayrNative.emblemCapacity(size)

    /** Frame a payload for an emblem (same framing a motion stream uses). */
    fun emblemStream(type: ContentType, label: String?, data: ByteArray): ByteArray =
        NayrNative.emblemStream(type.code, label ?: "", data)
            ?: throw NayrException("emblem stream could not be built")

    /** The circular mark itself, drawn from a stream. */
    fun emblemRender(stream: ByteArray, size: Int): GrayImage {
        val raw = NayrNative.emblemRender(stream, size)
            ?: throw NayrException("emblem render returned nothing")
        if (raw.size < 8) throw NayrException("emblem render returned nothing")
        fun u32(o: Int) = ((raw[o].toInt() and 0xFF) shl 24) or ((raw[o + 1].toInt() and 0xFF) shl 16) or
            ((raw[o + 2].toInt() and 0xFF) shl 8) or (raw[o + 3].toInt() and 0xFF)
        return GrayImage(u32(0), u32(4), raw.copyOfRange(8, raw.size))
    }

    /** Read a circular mark back into a payload. */
    fun emblemDecode(pixels: ByteArray, width: Int, height: Int): Payload {
        val raw = NayrNative.emblemDecode(pixels, width, height)
            ?: throw NayrException("emblem not readable")
        if (raw.size < 2) throw NayrException("emblem payload is empty")
        val type = raw[0].toInt() and 0xFF
        val labelLen = raw[1].toInt() and 0xFF
        val label = if (labelLen > 0) String(raw, 2, labelLen, Charsets.UTF_8) else null
        val start = 2 + labelLen
        return Payload(ContentType.of(type), label, raw.copyOfRange(start, raw.size))
    }

    // ---- NAYR-OPTICAL-1 --------------------------------------------------

    /** Bytes one optical code carries at a given image side. */
    fun opticalCapacity(size: Int = 1024): Int = NayrNative.opticalCapacity(size)

    /** Frame a payload for an optical code (the same framing a motion stream uses). */
    fun opticalStream(type: ContentType, label: String?, data: ByteArray): ByteArray =
        NayrNative.opticalStream(type.code, label ?: "", data)
            ?: throw NayrException("optical stream could not be built")

    /** Draw the optical code from a stream. */
    fun opticalRender(stream: ByteArray, size: Int): GrayImage {
        val raw = NayrNative.opticalRender(stream, size)
            ?: throw NayrException("the payload does not fit one optical code (${NayrNative.opticalCapacity(size)} bytes)")
        if (raw.size < 8) throw NayrException("optical render returned nothing")
        fun u32(o: Int) = ((raw[o].toInt() and 0xFF) shl 24) or ((raw[o + 1].toInt() and 0xFF) shl 16) or
            ((raw[o + 2].toInt() and 0xFF) shl 8) or (raw[o + 3].toInt() and 0xFF)
        return GrayImage(u32(0), u32(4), raw.copyOfRange(8, raw.size))
    }

    /** An optical code in its approved colours: dark data dots, violet frame. */
    data class RgbImage(val width: Int, val height: Int, val rgb: ByteArray)

    /** Draw the optical code in the colours the mark is published in. */
    fun opticalRenderColor(stream: ByteArray, size: Int): RgbImage {
        val raw = NayrNative.opticalRenderRgb(stream, size)
            ?: throw NayrException("optical render returned nothing")
        if (raw.size < 8) throw NayrException("optical render returned nothing")
        fun u32(o: Int) = ((raw[o].toInt() and 0xFF) shl 24) or ((raw[o + 1].toInt() and 0xFF) shl 16) or
            ((raw[o + 2].toInt() and 0xFF) shl 8) or (raw[o + 3].toInt() and 0xFF)
        return RgbImage(u32(0), u32(4), raw.copyOfRange(8, raw.size))
    }

    /** Read an optical code back into a payload. */
    fun opticalDecode(pixels: ByteArray, width: Int, height: Int): Payload {
        // The native layer tries both polarities and only accepts a frame that
        // looks like one, so a wrong reading cannot come back as data.
        val raw = NayrNative.opticalDecode(pixels, width, height)
            ?: throw NayrException("no optical code found in this image")
        if (raw.size < 2) throw NayrException("optical payload is empty")
        val type = raw[0].toInt() and 0xFF
        val labelLen = raw[1].toInt() and 0xFF
        val label = if (labelLen > 0) String(raw, 2, labelLen, Charsets.UTF_8) else null
        val start = 2 + labelLen
        return Payload(ContentType.of(type), label, raw.copyOfRange(start, raw.size))
    }

    /** Read a code from packed RGB bytes (three per pixel). */
    fun opticalDecodeRgb(rgb: ByteArray, width: Int, height: Int): Payload {
        val raw = NayrNative.opticalDecodeRgb(rgb, width, height)
            ?: throw NayrException("no optical code found in this image")
        if (raw.size < 2) throw NayrException("optical payload is empty")
        val type = raw[0].toInt() and 0xFF
        val labelLen = raw[1].toInt() and 0xFF
        val label = if (labelLen > 0) String(raw, 2, labelLen, Charsets.UTF_8) else null
        return Payload(ContentType.of(type), label, raw.copyOfRange(2 + labelLen, raw.size))
    }

    /** Engine self-test; 0 means every check passed. */
    fun selftest(): Int = NayrNative.selftest()

    fun selftestChecks(): Int = NayrNative.selftestChecks()

    /** Public key for a 32-byte identity secret. */
    fun identityPublic(secret: ByteArray): ByteArray = NayrNative.identityPublic(secret)

    /** The fingerprint a user compares out of band. */
    fun fingerprint(publicKey: ByteArray): String = NayrNative.fingerprint(publicKey)

    /** Real handshake + AEAD + replay + ACK between two in-process identities. */
    fun sessionLocalTest(): String = NayrNative.sessionLocalTest()

    /** Stateful multi-frame receiver (phase D), usable across app restarts. */
    class Receiver : AutoCloseable {
        private var handle: Long = NayrNative.readerNew()

        /** Feed one decoded frame. Returns [Outcome]. */
        fun accept(frame: ByteArray): Outcome = when (NayrNative.readerAccept(handle, frame)) {
            0 -> Outcome.STORED
            1 -> Outcome.DUPLICATE
            2 -> Outcome.COMPLETE
            3 -> Outcome.FOREIGN
            else -> Outcome.REJECTED
        }

        /** `received / total / missing indices / duplicates`. */
        fun progress(): Progress {
            val parts = NayrNative.readerProgress(handle).split('|')
            val missing = if (parts.size > 2 && parts[2].isNotEmpty()) {
                parts[2].split(',').mapNotNull { it.toIntOrNull() }
            } else {
                emptyList()
            }
            return Progress(
                received = parts.getOrNull(0)?.toIntOrNull() ?: 0,
                total = parts.getOrNull(1)?.toIntOrNull() ?: 0,
                missing = missing,
                duplicates = parts.getOrNull(3)?.toIntOrNull() ?: 0,
            )
        }

        /** The reassembled text, or throws if frames are still missing. */
        fun finish(): String = NayrNative.readerFinish(handle)

        override fun close() {
            if (handle != 0L) {
                NayrNative.readerFree(handle)
                handle = 0
            }
        }
    }

    enum class Outcome { STORED, DUPLICATE, COMPLETE, FOREIGN, REJECTED }

    data class Progress(val received: Int, val total: Int, val missing: List<Int>, val duplicates: Int) {
        val isComplete: Boolean get() = total > 0 && missing.isEmpty()
        val text: String
            get() = if (total == 0) "waiting for the first frame" else
                "$received / $total frames" +
                    (if (missing.isEmpty()) "" else ", missing ${missing.joinToString(",")}")
    }

    data class GrayImage(val width: Int, val height: Int, val pixels: ByteArray) {
        override fun equals(other: Any?): Boolean =
            other is GrayImage && other.width == width && other.height == height &&
                other.pixels.contentEquals(pixels)

        override fun hashCode(): Int = (width * 31 + height) * 31 + pixels.contentHashCode()
    }

    data class EncodedSequence(val buffer: ByteArray, val frameCount: Int) {
        override fun equals(other: Any?): Boolean =
            other is EncodedSequence && other.frameCount == frameCount && other.buffer.contentEquals(buffer)

        override fun hashCode(): Int = frameCount * 31 + buffer.contentHashCode()
    }
}

/** Any failure reported by the native engine, carrying its NAYR error code. */
class NayrException(message: String) : RuntimeException(message)

/**
 * The native declarations. Package and class name are part of the ABI: the Rust
 * side exports `Java_nayr_sdk_NayrNative_*`.
 */
internal object NayrNative {
    @JvmStatic external fun abiVersion(): Int
    @JvmStatic external fun version(): String
    @JvmStatic external fun engines(): String
    @JvmStatic external fun maxTextBytes(): Int
    @JvmStatic external fun encodePayload(type: Int, label: String, data: ByteArray): ByteArray
    @JvmStatic external fun decodePayload(frame: ByteArray): ByteArray
    @JvmStatic external fun encodeText(text: String): ByteArray
    @JvmStatic external fun decodeFrame(frame: ByteArray): String
    @JvmStatic external fun encodeSequence(text: String): ByteArray
    @JvmStatic external fun decodeSequence(buffer: ByteArray, count: Int): String
    @JvmStatic external fun renderGray(frame: ByteArray, width: Int): ByteArray
    @JvmStatic external fun decodeGray(pixels: ByteArray, width: Int, height: Int): ByteArray
    @JvmStatic external fun opticalRoundtrip(text: String): String
    @JvmStatic external fun selftest(): Int
    @JvmStatic external fun selftestChecks(): Int
    @JvmStatic external fun identityPublic(secret: ByteArray): ByteArray
    @JvmStatic external fun fingerprint(publicKey: ByteArray): String
    @JvmStatic external fun sessionLocalTest(): String
    @JvmStatic external fun opticalStream(type: Int, label: String, data: ByteArray): ByteArray?
    @JvmStatic external fun opticalCapacity(size: Int): Int
    @JvmStatic external fun opticalRender(stream: ByteArray, size: Int): ByteArray?
    @JvmStatic external fun opticalRenderRgb(stream: ByteArray, size: Int): ByteArray?
    @JvmStatic external fun opticalDecode(pixels: ByteArray, width: Int, height: Int): ByteArray?
    @JvmStatic external fun opticalDecodeRgb(rgb: ByteArray, width: Int, height: Int): ByteArray?
    @JvmStatic external fun emblemStream(type: Int, label: String, data: ByteArray): ByteArray?
    @JvmStatic external fun emblemCapacity(size: Int): Int
    @JvmStatic external fun emblemRender(stream: ByteArray, size: Int): ByteArray?
    @JvmStatic external fun emblemDecode(pixels: ByteArray, width: Int, height: Int): ByteArray?
    @JvmStatic external fun motionEncodeStream(type: Int, label: String, data: ByteArray): ByteArray
    @JvmStatic external fun motionFrameCount(stream: ByteArray): Int
    @JvmStatic external fun motionRenderFrame(stream: ByteArray, index: Int, size: Int): ByteArray
    @JvmStatic external fun motionReaderNew(): Long
    @JvmStatic external fun motionReaderAccept(handle: Long, pixels: ByteArray, width: Int, height: Int): Int
    @JvmStatic external fun motionReaderProgress(handle: Long): String?
    @JvmStatic external fun motionReaderFinish(handle: Long): ByteArray?
    @JvmStatic external fun motionReaderFree(handle: Long)
    @JvmStatic external fun readerNew(): Long
    @JvmStatic external fun readerAccept(handle: Long, frame: ByteArray): Int
    @JvmStatic external fun readerProgress(handle: Long): String
    @JvmStatic external fun readerFinish(handle: Long): String
    @JvmStatic external fun readerFree(handle: Long)
}
