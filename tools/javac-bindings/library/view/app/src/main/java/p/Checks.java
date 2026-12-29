package p;

/** Two overloads: which of them a call means is told by the type of its argument. */
class Checks {
  static void check(String name, Runnable task) {}

  static void check(String name, Integer count) {}
}
