package a;

import b.ReceiverMembers.Step;

/** In the package of what `Step` does not inherit, since it is in another. */
class Climb {
    int past(Step step) {
        return step.lift(3); // proves: lift
    }

    int inherited(Step step) {
        return step.hold(1); // proves: hold
    }
}
