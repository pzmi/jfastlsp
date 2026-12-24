package b;

import a.Coin;
import a.Metal;
import a.Names;
import a.Shape;
import a.Suit;
import a.Token;
import a.Vault;
import java.util.List;

class Members {
    static class Inner {
        static int depth = 1;

        static int level() {
            return Inner.depth; // proves: depth
        }
    }

    int fields(Object o) {
        int a = Coin.SIDES; // proves: SIDES
        int b = Coin.DENSITY; // proves: DENSITY
        int c = Coin.EDGES; // proves: EDGES
        int e = Suit.HEARTS.ordinal(); // proves: HEARTS
        int f = Vault.DOORS; // proves: DOORS
        int g = Coin.Side.OF.weight; // refuses: OF (behind a longer name)
        return Coin . SIDES; // proves: SIDES
    }

    int calls() {
        int a = Coin.flip(1); // proves: flip
        int b = Coin.flip(1, 2); // proves: flip
        int c = Coin.melt(); // proves: melt
        int d = Coin.cast(3); // proves: cast
        int e = Shape.unit(); // proves: unit
        int f = Coin.toss(1); // refuses: toss (two take one argument)
        int g = Vault.open(1); // refuses: open (the class above may have one)
        int h = Coin.stack(null, null, null); // proves: stack
        int i = Suit.valueOf("CLUBS").ordinal(); // refuses: valueOf (declared nowhere)
        int k = Token.spend(1); // refuses: spend (the class above is not proved to be of the view)
        int l = Token.VALUE; // proves: VALUE
        int j = List.of().size(); // refuses: of (outside the view)
        return Coin.<Object>flip(1); // refuses: flip (its type arguments hide the name before it)
    }

    int arguments() {
        return Names.only(Coin.flip(Metal.cast(1))); // proves: cast
    }
}
