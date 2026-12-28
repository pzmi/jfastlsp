package b;

/** A parameter's name with an escape: its method's signature is not followed. */
class ErasedEscaped<T> {
    public int escaped(T \u0061) {
        return 1;
    }
}
