package p;

import lib.Task;

class Uses {
  void use() {
    // Without the library javac does not know what a Task is, and binds the call to neither.
    Checks.check("a", new Task());
  }
}
