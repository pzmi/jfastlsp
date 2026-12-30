package p;

import static p.Own.none;
import static p.Own.some;

/** An import of the file itself names nothing that is private. */
class Own {
  static void some() {}

  private static void some(int count) {}

  private static void none() {}
}
