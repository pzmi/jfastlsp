package p;

/** Which one a call means is not known where the type of a parameter and of the argument is not. */
class Overloads {
  static void take(missing.Library one) {}

  static void take(Runnable one) {}

  static void use() {
    take(new missing.Library());
  }
}
