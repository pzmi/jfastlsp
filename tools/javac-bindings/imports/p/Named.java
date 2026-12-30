package p;

/** The members that the static imports of `q/Uses.java` name. */
public class Named extends Above {
  public static final int ONE = 1;

  public static void once() {}

  public static void twice() {}

  public static void twice(int count) {}

  /** A field and a method of one name: both are imported. */
  public static final String both = "";

  public static void both() {}

  /** No static import names one that is not static. */
  public static void mixed() {}

  public void mixed(int count) {}

  /** Not seen from another package. */
  static void near() {}

  public static void near(int count) {}

  /** In place of `Above`'s. */
  public static void hidden() {}

  public static class Inner {}
}
