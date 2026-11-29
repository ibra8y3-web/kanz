package store.almasdar;

import java.io.*;
import java.util.*;
import java.util.zip.Deflater;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.InflaterInputStream;

/**
 * Kanz Lite patch: an rsync-style binary diff between two APKs.
 *
 * The phone rebuilds the exact new file byte for byte, so the APK signature stays valid and the
 * install is the same one the developer published. Only the pieces that actually changed travel.
 *
 * File: header line "KZP1 <oldsha> <newsha> <newsize> <ops>\n", then zlib-compressed ops:
 *   'C' + u32 len + u64 offset    copy from the old file
 *   'A' + u32 len + raw bytes     literal
 *
 * The same class makes patches (crawler side, on GitHub Actions) and applies them (app side).
 */
public final class Patch {

  static final int BLK = 64;

  // ---------------- apply (phone) ----------------
  public static void apply(File oldFile, File patchFile, File out) throws IOException {
    InputStream in = new InflaterInputStream(new BufferedInputStream(new FileInputStream(patchFile), 1 << 16));
    try {
      String head = line(in);
      if (head == null || !head.startsWith("KZP1 ")) throw new IOException("patch");
      RandomAccessFile raf = oldFile != null && oldFile.isFile() ? new RandomAccessFile(oldFile, "r") : null;
      FileOutputStream o = new FileOutputStream(out);
      try {
        byte[] buf = new byte[1 << 16];
        while (true) {
          int t = in.read();
          if (t < 0) break;
          if (t == 'C') {
            long len = u32(in);
            long off = u64(in);
            if (raf == null) throw new IOException("old file missing");
            raf.seek(off);
            long left = len;
            while (left > 0) {
              int n = raf.read(buf, 0, (int) Math.min(buf.length, left));
              if (n <= 0) throw new IOException("short read");
              o.write(buf, 0, n); left -= n;
            }
          } else if (t == 'A') {
            long len = u32(in);
            long left = len;
            while (left > 0) {
              int n = in.read(buf, 0, (int) Math.min(buf.length, left));
              if (n <= 0) throw new IOException("short patch");
              o.write(buf, 0, n); left -= n;
            }
          } else throw new IOException("bad op " + t);
        }
        o.flush();
      } finally {
        try { o.close(); } catch (Exception e) { }
        if (raf != null) try { raf.close(); } catch (Exception e) { }
      }
    } finally { try { in.close(); } catch (Exception e) { } }
  }

  static String line(InputStream in) throws IOException {
    StringBuilder sb = new StringBuilder();
    int c;
    while ((c = in.read()) >= 0) { if (c == '\n') break; sb.append((char) c); if (sb.length() > 4096) break; }
    return sb.length() == 0 ? null : sb.toString();
  }

  static long u32(InputStream in) throws IOException {
    long v = 0;
    for (int i = 0; i < 4; i++) { int c = in.read(); if (c < 0) throw new IOException("eof"); v |= ((long) c) << (8 * i); }
    return v;
  }

  static long u64(InputStream in) throws IOException {
    long v = 0;
    for (int i = 0; i < 8; i++) { int c = in.read(); if (c < 0) throw new IOException("eof"); v |= ((long) c) << (8 * i); }
    return v;
  }

  // ---------------- make (crawler side) ----------------
  public static long make(File oldFile, File newFile, File out) throws IOException {
    byte[] old = read(oldFile), neu = read(newFile);
    HashMap<Long, Integer> idx = new HashMap<>(Math.max(16, old.length / BLK * 2));
    for (int off = 0; off + BLK <= old.length; off += BLK) {
      long k = weak(old, off);
      if (!idx.containsKey(k)) idx.put(k, off);
    }
    Deflater def = new Deflater(9);
    DataOutputStream o = new DataOutputStream(new DeflaterOutputStream(new BufferedOutputStream(new FileOutputStream(out), 1 << 16), def, 1 << 16));
    ByteArrayOutputStream ops = new ByteArrayOutputStream(1 << 16);
    long literalStart = 0;
    int i = 0, n = neu.length, opsCount = 0;
    while (i + BLK <= n) {
      long k = weak(neu, i);
      Integer off = idx.get(k);
      if (off == null || !eq(old, off, neu, i, BLK)) { i++; continue; }
      // flush the literal run before this copy
      if (i > literalStart) { opsCount += addOp(ops, neu, (int) literalStart, i - (int) literalStart); }
      int ln = BLK;
      while (i + ln < n && off + ln < old.length && neu[i + ln] == old[off + ln]) ln++;
      opsCount += copyOp(ops, ln, off);
      i += ln;
      literalStart = i;
    }
    if (literalStart < n) opsCount += addOp(ops, neu, (int) literalStart, n - (int) literalStart);
    o.write(("KZP1 " + sha(oldFile) + " " + sha(newFile) + " " + n + " " + opsCount + "\n").getBytes("UTF-8"));
    o.write(ops.toByteArray());
    o.close();
    return opsCount;
  }

  static int addOp(ByteArrayOutputStream o, byte[] b, int off, int len) {
    o.write('A'); u32(o, len); o.write(b, off, len);
    return 1;
  }

  static int copyOp(ByteArrayOutputStream o, int len, int off) {
    o.write('C'); u32(o, len); u64(o, off);
    return 1;
  }

  static void u32(ByteArrayOutputStream o, long v) {
    for (int i = 0; i < 4; i++) o.write((int) ((v >>> (8 * i)) & 0xFF));
  }

  static void u64(ByteArrayOutputStream o, long v) {
    for (int i = 0; i < 8; i++) o.write((int) ((v >>> (8 * i)) & 0xFF));
  }

  /** rsync rolling checksum over BLK bytes at off (a=byte sum, b=weighted sum) */
  static long weak(byte[] b, int off) {
    int a = 0, c = 0;
    for (int k = 0; k < BLK; k++) { a += b[off + k] & 0xFF; c += (BLK - k) * (b[off + k] & 0xFF); }
    return ((long) (a & 0xFFFF) << 16) | (c & 0xFFFF);
  }

  static boolean eq(byte[] a, int ao, byte[] b, int bo, int len) {
    for (int k = 0; k < len; k++) if (a[ao + k] != b[bo + k]) return false;
    return true;
  }

  static byte[] read(File f) throws IOException {
    byte[] b = new byte[(int) f.length()];
    DataInputStream in = new DataInputStream(new BufferedInputStream(new FileInputStream(f), 1 << 16));
    try { in.readFully(b); } finally { in.close(); }
    return b;
  }

  public static String sha(File f) throws IOException {
    try {
      java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-256");
      InputStream in = new BufferedInputStream(new FileInputStream(f), 1 << 16);
      byte[] b = new byte[1 << 16]; int n;
      while ((n = in.read(b)) > 0) md.update(b, 0, n);
      in.close();
      StringBuilder sb = new StringBuilder();
      for (byte x : md.digest()) sb.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
      return sb.toString();
    } catch (IOException e) { throw e; } catch (Exception e) { throw new IOException("sha"); }
  }

  /** crawler entry point: java Patch.java make <old> <new> <out.patch> */
  public static void main(String[] a) throws Exception {
    if (a.length == 4 && a[0].equals("make")) {
      File old = new File(a[1]), neu = new File(a[2]), out = new File(a[3]);
      long t0 = System.currentTimeMillis();
      long ops = make(old, neu, out);
      System.out.println("patch " + out.length() + " bytes (" + (100.0 * out.length() / neu.length()) + "% of " +
          neu.length() + "), ops=" + ops + ", " + (System.currentTimeMillis() - t0) + " ms");
    } else if (a.length == 4 && a[0].equals("apply")) {
      apply(new File(a[1]), new File(a[2]), new File(a[3]));
      System.out.println("ok " + sha(new File(a[3])));
    } else System.out.println("usage: make|apply <old> <new|patch> <out>");
  }
}
