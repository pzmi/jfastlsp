package a;

/** Fields for types of another package below it: what their types' names mean here is not what they mean there. */
public class Shelf<Coin> {
    /** A type variable by the name of a class of this package and of `b`'s imports. */
    protected Coin held;
    /** This package's; `b` has one too. */
    protected Crate crate = new Crate();
    /** Its own; types below have one too. */
    protected Slot slot = new Slot();
    public static final Crate SPARE = new Crate();
    private Crate hidden = new Crate();

    public static class Slot {
        public int room(int seed) {
            return 1;
        }
    }

    public class Inside {
        /** The type variable of the type around. */
        protected Coin given;
    }
}
