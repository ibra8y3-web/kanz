package nayr.sdk

import java.io.File

/**
 * Kotlin binding test: runs the shared cross-platform vectors through the native
 * library and checks the optical path, the multi-frame receiver and a real
 * session. Exits non-zero on the first failure.
 *
 *   gradle -p bindings/kotlin run
 */
fun main(args: Array<String>) {
    val vectors = File(args.firstOrNull() ?: "../../bindings/vectors/roundtrip-vectors.tsv")
    var failures = 0
    fun check(ok: Boolean, what: String) {
        if (!ok) {
            failures++
            println("  FAIL $what")
        }
    }

    println("NAYR Kotlin binding test")
    println("  abi=${Nayr.abiVersion()} version=${Nayr.version()}")
    println("  engines: ${Nayr.engines().joinToString(" ")}")
    println("  max text payload: ${Nayr.maxTextBytes()} bytes")

    val hex = { b: ByteArray -> b.joinToString("") { "%02x".format(it) } }
    val unhex = { s: String -> ByteArray(s.length / 2) { s.substring(it * 2, it * 2 + 2).toInt(16).toByte() } }

    vectors.readLines().filter { it.isNotBlank() && !it.startsWith("#") }.forEach { line ->
        val parts = line.split('\t')
        val text = String(unhex(parts[0]), Charsets.UTF_8)
        val frame = Nayr.encodeText(text)
        check(hex(frame) == parts[1], "encodeText matches the vector for ${text.take(20)}")
        check(Nayr.decodeFrame(frame) == text, "decodeFrame returns the text")
        val bad = frame.copyOf()
        bad[bad.size - 3] = (bad[bad.size - 3].toInt() xor 0x40).toByte()
        check(runCatching { Nayr.decodeFrame(bad) }.isFailure, "corrupted frame is refused")
        val seq = Nayr.encodeSequence(text)
        check(hex(seq.buffer) == parts[3], "encodeSequence matches the vector")
        check(seq.frameCount == parts[2].toInt(), "frame count matches the vector")
        check(Nayr.decodeSequence(seq) == text, "decodeSequence reassembles the text")
    }

    // Multi-frame transfer through the stateful receiver, out of order.
    val long = "NAYR ".repeat(300)
    val seq = Nayr.encodeSequence(long)
    check(seq.frameCount > 1, "long text splits into several frames")
    val frames = Nayr.frames(seq.buffer)
    Nayr.Receiver().use { rx ->
        frames.reversed().forEach { rx.accept(it) }
        check(rx.accept(frames[0]) == Nayr.Outcome.DUPLICATE, "duplicate frame is reported")
        check(rx.progress().isComplete, "receiver reports completion")
        check(rx.finish() == long, "receiver reassembles the text")
    }

    // Optical path.
    val first = frames[0]
    val img = Nayr.renderGray(first, 640)
    check(img.width > 0 && img.pixels.size == img.width * img.height, "renderGray")
    check(Nayr.decodeGray(img.pixels, img.width, img.height).contentEquals(first), "decodeGray")
    check(Nayr.opticalRoundtrip("مرحبا NAYR") == "مرحبا NAYR", "opticalRoundtrip")
    println("  optical frame: ${img.width}x${img.height} px, ${first.size} bytes")

    // Motion path: encode a payload into a motion stream, render every frame,
    // feed the frames back into the reader, and check the payload survives.
    val motionBytes = "رمز متحرك NAYR 2.0".toByteArray()
    val stream = Nayr.motionStream(Nayr.ContentType.TEXT, "اختبار", motionBytes)
    val player = Nayr.MotionPlayer(stream)
    check(player.frameCount > 0, "motion frame count")
    val mrx = Nayr.MotionReceiver()
    var motionDone = false
    var seen = 0
    while (!motionDone && seen < player.frameCount * 2) {
        val g = player.render(seen % player.frameCount, 720)
        motionDone = mrx.accept(g.pixels, g.width, g.height)
        seen++
    }
    check(motionDone, "motion reader completed after $seen frames")
    val got = mrx.finish()
    check(got.type == Nayr.ContentType.TEXT, "motion content type")
    check(got.label == "اختبار", "motion label")
    check(got.data.contentEquals(motionBytes), "motion payload bytes")
    mrx.close()
    println("  motion: ${player.frameCount} frames, ${motionBytes.size} bytes, reassembled in $seen")

    // Emblem path: the circular mark, drawn and read back through JNI.
    val emblemText = "شعار ناير الدائري".toByteArray()
    val es = Nayr.emblemStream(Nayr.ContentType.TEXT, "شعار", emblemText)
    check(es.size <= Nayr.emblemCapacity(1024), "emblem fits: ${es.size} of ${Nayr.emblemCapacity(1024)}")
    val eimg = Nayr.emblemRender(es, 1024)
    val back = Nayr.emblemDecode(eimg.pixels, eimg.width, eimg.height)
    check(back.type == Nayr.ContentType.TEXT, "emblem type")
    check(back.label == "شعار", "emblem label")
    check(back.data.contentEquals(emblemText), "emblem payload bytes")
    println("  emblem: ${eimg.width}x${eimg.height} px, ${es.size} bytes of ${Nayr.emblemCapacity(1024)} capacity")

    // Optical path: the full cycle the app runs — text to code to a PNG file on
    // disk and back, not just in memory.
    val opticalText = "الكود البصري من ناير".toByteArray()
    val os = Nayr.opticalStream(Nayr.ContentType.TEXT, "كود", opticalText)
    check(os.size <= Nayr.opticalCapacity(1024), "optical fits: ${os.size} of ${Nayr.opticalCapacity(1024)}")
    check(
        runCatching { Nayr.opticalRender(ByteArray(Nayr.opticalCapacity(1024) + 1), 1024) }.isFailure,
        "a payload over capacity is refused, not drawn blank",
    )
    val oimg = Nayr.opticalRender(os, 1024)
    check(oimg.width == 1024 && oimg.height == 1024, "optical is 1024 square")
    val png = java.io.File.createTempFile("nayr-optical", ".png")
    run {
        val bi = java.awt.image.BufferedImage(1024, 1024, java.awt.image.BufferedImage.TYPE_BYTE_GRAY)
        for (y in 0 until 1024) for (x in 0 until 1024) {
            bi.raster.setSample(x, y, 0, oimg.pixels[y * 1024 + x].toInt() and 0xFF)
        }
        javax.imageio.ImageIO.write(bi, "png", png)
    }
    val read = javax.imageio.ImageIO.read(png)
    // Read the samples straight out of the raster: getRGB on a TYPE_BYTE_GRAY
    // image applies a colour-space conversion and shifts the values, which is a
    // trap for a threshold-based detector.
    val px = ByteArray(read.width * read.height)
    val raster = read.raster
    for (y in 0 until read.height) for (x in 0 until read.width) {
        px[y * read.width + x] = raster.getSample(x, y, 0).toByte()
    }
    val oback = Nayr.opticalDecode(px, read.width, read.height)
    check(oback.type == Nayr.ContentType.TEXT, "optical type")
    check(oback.label == "كود", "optical label")
    check(oback.data.contentEquals(opticalText), "optical payload bytes after a PNG file roundtrip")
    check(
        runCatching { Nayr.opticalDecode(ByteArray(1024 * 1024) { 0xFF.toByte() }, 1024, 1024) }.isFailure,
        "a blank image is refused with a message",
    )
    // Violet on white, the way the app draws and reads it.
    run {
        val ink = intArrayOf(0x5B, 0x2B, 0xFF)
        val px2 = ByteArray(1024 * 1024)
        for (i in px2.indices) {
            val v = oimg.pixels[i].toInt() and 0xFF
            val t = 1f - v / 255f
            val r = (ink[0] + ((255 - ink[0]) * t)).toInt()
            val g = (ink[1] + ((255 - ink[1]) * t)).toInt()
            val b = (ink[2] + ((255 - ink[2]) * t)).toInt()
            px2[i] = ((r * 299 + g * 587 + b * 114) / 1000).toByte()
        }
        val violet = runCatching { Nayr.opticalDecode(px2, 1024, 1024) }
        check(violet.isSuccess, "violet on white reads back: ${violet.exceptionOrNull()?.message}")
        check(violet.getOrNull()?.data?.contentEquals(opticalText) == true, "violet payload bytes")
        println("  optical violet: read back with ink #5B2BFF on white")
    }

    // The published colours: dark data dots, violet frame and anchor.
    run {
        val rgbImg = Nayr.opticalRenderColor(os, 1024)
        val lum = ByteArray(rgbImg.width * rgbImg.height)
        var dark = 0
        var violet = 0
        for (i in lum.indices) {
            val r = rgbImg.rgb[i * 3].toInt() and 0xFF
            val g = rgbImg.rgb[i * 3 + 1].toInt() and 0xFF
            val b = rgbImg.rgb[i * 3 + 2].toInt() and 0xFF
            if (r == 0x11 && g == 0x11 && b == 0x11) dark++
            if (r == 0x5B && g == 0x2B && b == 0xFF) violet++
            lum[i] = ((r * 299 + g * 587 + b * 114) / 1000).toByte()
        }
        val back = runCatching { Nayr.opticalDecode(lum, rgbImg.width, rgbImg.height) }
        check(back.isSuccess, "published colours read back: ${back.exceptionOrNull()?.message}")
        check(back.getOrNull()?.data?.contentEquals(opticalText) == true, "published colours payload")
        check(dark > violet, "data dots are the dark layer: dark=$dark violet=$violet")
        println("  optical colours: dark dots $dark px, violet frame $violet px, read back OK")
    }

    println("  optical code: ${oimg.width}x${oimg.height} px, ${os.size} bytes of ${Nayr.opticalCapacity(1024)} capacity, read back from a ${png.length()}-byte PNG file")
    png.delete()

    // Identity, session, self-test.
    val secret = ByteArray(32) { it.toByte() }
    val pub = Nayr.identityPublic(secret)
    check(Nayr.fingerprint(pub).count { it == '-' } == 3, "fingerprint has four groups")
    val report = Nayr.sessionLocalTest()
    check(report.contains("aead=true") && report.contains("replay_refused=true"), "session: $report")
    println("  session: $report")
    check(Nayr.selftest() == 0, "engine selftest")
    println("  selftest: ${Nayr.selftestChecks()} checks")

    println(if (failures == 0) "KOTLIN BINDING OK" else "KOTLIN BINDING FAILED ($failures)")
    if (failures != 0) kotlin.system.exitProcess(1)
}
