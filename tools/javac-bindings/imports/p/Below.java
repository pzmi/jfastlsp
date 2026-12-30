package p;

import static p.Below.give;
import static p.Below.same;

/** Whether `give` hides the one above is not known, for neither parameter's type is; `same` is written alike. */
class Below extends Under {
  static void give(missing.One one) {}

  static void same(missing.One one) {}

  static void use() {
    Below.give(new missing.Other());
    Below.same(new missing.One());
    new Reader().apply(new missing.One());
  }
}

/** `Function`'s `apply` is no second method here: its parameter is this one's. */
class Reader implements java.util.function.Function<missing.One, String> {
  public String apply(missing.One one) {
    return "";
  }
}

class Under {
  static void give(missing.Other other) {}

  static void same(missing.One one) {}
}
