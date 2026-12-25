package p;

import lombok.AccessLevel;
import lombok.AllArgsConstructor;
import lombok.Builder;
import lombok.Getter;
import lombok.experimental.ExtensionMethod;
import lombok.experimental.FieldDefaults;
import lombok.experimental.Helper;
import lombok.val;

class Part {
  @Getter Integer size;
  @Getter Part next;

  void mark() {}
}

@FieldDefaults(level = AccessLevel.PRIVATE)
class Hidden {
  int depth;
}

@AllArgsConstructor
class Sized {
  Integer size;

  Sized(CharSequence text) {}

  Sized(String text) {}
}

/** What the second reading of CorpusBindings.java, without Lombok, says of each use; `../expected.tsv` has the rows. */
class Cases {
  static int depth;

  static void take(Long number) {}

  static void take(Integer number) {}

  static class Inner extends Hidden {
    int read() {
      // Otherwise: Lombok makes the inherited field private.
      return depth;
    }
  }

  Sized create(Part part) {
    // Otherwise, though the argument has no known type: the constructor is Lombok's, so it is no overload to pick here.
    return new Sized(part.getSize());
  }

  void choose(Part part) {
    // Not judged: one of two overloads, for want of the argument's type.
    Cases.take(part == null ? null : part.getSize());
  }

  void go(Part part) {
    // Not judged: the type it is selected from is not known.
    part.getNext().mark();
  }

  int count() {
    // Otherwise: `val` is a type without the method.
    val cases = new Cases();
    return cases.count();
  }
}

class Told {
  void say() {}
}

class Ext {
  public static void say(Told told) {}
}

@ExtensionMethod(Ext.class)
class Sent {
  void go(Told told) {
    // Otherwise: Lombok calls `Ext.say(told)`.
    told.say();
  }
}

class Helped {
  void say() {}

  void go() {
    @Helper
    class Near {
      void say() {}
    }
    // Otherwise: Lombok calls `Near.say()`.
    say();
  }
}

class Base {
  void both(Long number) {}

  void both(Integer number) {}

  void take(Long number) {}

  void take(Integer number) {}
}

class Sub extends Base {
  void take(String text) {}

  @Override
  void both(Long number) {}

  @Override
  void both(Integer number) {}

  void go(Part part) {
    // Not judged: plain calls, and the class around has one of its own and two of `Base`.
    take(part.getSize());
    take("" + part.getSize());
  }
}

class Far {
  void take(Long number) {}

  void take(Integer number) {}
}

@FieldDefaults(level = AccessLevel.PRIVATE)
class OfFar {
  Far depth;
}

@FieldDefaults(level = AccessLevel.PRIVATE)
class OfSub {
  Sub depth;
}

@FieldDefaults(level = AccessLevel.PRIVATE)
class OfBase {
  Base depth;
}

/** Another receiver without Lombok, and an argument of no known type: javac picks one, and what it was with Lombok is none. */
class FromBase {
  Base depth;

  class First extends OfFar {
    void go(Part part) {
      // Otherwise: `Far` has the name, and is no `Base`.
      depth.take(part.getSize());
    }
  }

  class Second extends OfSub {
    void go(Part part) {
      // Otherwise: `Sub` overrides both.
      depth.both(part.getSize());
    }
  }
}

class FromSub {
  Sub depth;

  class Third extends OfBase {
    void go(Part part) {
      // Otherwise: a `Base` has no `take(String)`.
      depth.take("" + part.getSize());
    }
  }

  class Fourth extends OfBase {
    void go(Part part) {
      // Not judged: `take(Integer)` is the `Base`'s too.
      depth.take(part.getSize());
    }
  }
}

class Bound {
  // Not judged, each: the variable's bound has the method.
  <T extends Sub> void one(T t, Part part) {
    t.take(part.getSize());
  }

  <T extends Sub & Runnable> void two(T t, Part part) {
    t.take(part.getSize());
  }

  <S extends Sub, T extends S> void three(T t, Part part) {
    t.take(part.getSize());
  }
}

@Builder
class Built {
  // Taken away: Lombok leaves no `Default`.
  @Builder.Default int one = 1;
}
