//! Where a call of an accessor that Lombok writes leads: to its field, as likely, never `exact` (PROJ-06).
//!
//! Each case was compiled with Lombok 1.18.38: javac binds every name that leads to a field here to a method that Lombok added,
//! and those that lead nowhere to a written one, to none, or to one that is not worked out.

use jfl_application::QueryCache;
use jfl_application::queries::QueryConfig;
use jfl_domain::Reason;

use super::given::World;
use super::lent::view;

/// A file, its text from the called name on, the name, and where that leads: a file and its text from the field's name on.
pub(super) type Asked = (
    &'static str,
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
);

/// What a case shows, its files (a line `=== <path>` before each), and what is asked.
pub(super) type Case = (&'static str, &'static str, &'static [Asked]);

pub(super) const CASES: [Case; 51] = [
    (
        "a getter and a setter on the class",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter
class A {
    private int total;
    private boolean open;
    private boolean isDone;
    private Boolean isOld;
    int uShape;
    int URL;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setTotal(1);
        a.isOpen();
        a.setOpen(true);
        a.isDone();
        a.setDone(true);
        a.getIsOld();
        a.getUShape();
        a.getURL();
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal();",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "setTotal(1)",
                "setTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "isOpen()",
                "isOpen",
                Some(("p/A.java", "open;")),
            ),
            (
                "p/U.java",
                "setOpen(",
                "setOpen",
                Some(("p/A.java", "open;")),
            ),
            (
                "p/U.java",
                "isDone()",
                "isDone",
                Some(("p/A.java", "isDone;")),
            ),
            (
                "p/U.java",
                "setDone(",
                "setDone",
                Some(("p/A.java", "isDone;")),
            ),
            (
                "p/U.java",
                "getIsOld()",
                "getIsOld",
                Some(("p/A.java", "isOld;")),
            ),
            (
                "p/U.java",
                "getUShape()",
                "getUShape",
                Some(("p/A.java", "uShape;")),
            ),
            ("p/U.java", "getURL()", "getURL", Some(("p/A.java", "URL;"))),
        ],
    ),
    (
        "on the field alone",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;

class A {
    @Getter private int total;
    @Setter private int other;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setOther(1);
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "setOther",
                "setOther",
                Some(("p/A.java", "other;")),
            ),
        ],
    ),
    (
        "@Data, and the methods of an object, which are no field's",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Data
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setTotal(2);
        a.canEqual(a);
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "setTotal",
                "setTotal",
                Some(("p/A.java", "total;")),
            ),
            ("p/U.java", "canEqual", "canEqual", None),
        ],
    ),
    (
        "beside a builder",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Builder
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        A.builder();
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "builder()",
                "builder",
                Some(("p/A.java", "A {")),
            ),
        ],
    ),
    (
        "in an enum",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
enum A {
    ONE;
    private String code;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getCode();
    }
}
",
        &[(
            "p/U.java",
            "getCode",
            "getCode",
            Some(("p/A.java", "code;")),
        )],
    ),
    (
        "inherited, through two classes and another package",
        "=== o/Base.java
package o;
import lombok.*;
import lombok.experimental.*;
@Getter
public class Base {
    private long id;
    @Getter(AccessLevel.PRIVATE) private int hid;
}
=== o/Mid.java
package o;
public class Mid extends Base { }
=== p/A.java
package p;
import o.Mid;
class A extends Mid { }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getId();
    }
}
",
        &[(
            "p/U.java",
            "getId",
            "getId",
            Some((
                "o/Base.java",
                "id;
 ",
            )),
        )],
    ),
    (
        "not through a parent named with its package, whose first name may be a type outside the view",
        "=== o/Base.java
package o;
import lombok.*;
import lombok.experimental.*;
@Getter
public class Base {
    private long id;
    @Getter(AccessLevel.PRIVATE) private int hid;
}
=== o/Mid.java
package o;
public class Mid extends Base { }
=== p/A.java
package p;
class A extends o.Mid { }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getId();
    }
}
",
        &[("p/U.java", "getId", "getId", None)],
    ),
    (
        "below a parent that the view does not have",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A extends java.util.ArrayList<String> {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
    }
}
",
        &[(
            "p/U.java",
            "getTotal",
            "getTotal",
            Some(("p/A.java", "total;")),
        )],
    ),
    (
        "over a method of an interface and of a parent",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A extends P implements I {
    private String code;
    private String kind;
}
interface I { String getCode(); }
class P { public String getKind() { return null; } }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getCode();
        a.getKind();
    }
}
",
        &[
            (
                "p/U.java",
                "getCode",
                "getCode",
                Some(("p/A.java", "code;")),
            ),
            (
                "p/U.java",
                "getKind",
                "getKind",
                Some(("p/A.java", "kind;")),
            ),
        ],
    ),
    (
        "a written one with other arguments stops it, for that call alone where it takes them",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
    private int most;
    int getTotal(int by) { return by; }
    int getMost() { return 1; }
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal(1);
        a.getMost();
    }
}
",
        &[
            ("p/U.java", "getTotal(1)", "getTotal", None),
            ("p/U.java", "getMost()", "getMost", None),
        ],
    ),
    (
        "a written one nearer than the parent's field",
        "=== p/Base.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class Base { private int total; private int rest; }
=== p/A.java
package p;
class A extends Base { public int getTotal() { return 1; } }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.getRest();
    }
}
",
        &[
            ("p/U.java", "getTotal", "getTotal", None),
            (
                "p/U.java",
                "getRest",
                "getRest",
                Some(("p/Base.java", "rest;")),
            ),
        ],
    ),
    (
        "what the class's annotation leaves out",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter
class A {
    static int shared;
    final int fixed = 1;
    int $inner;
    @Getter(AccessLevel.NONE) private int shut;
    @Getter static int told;
    private int open;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getFixed();
        A.getTold();
        a.setShut(1);
        a.getOpen();
    }
}
",
        &[
            (
                "p/U.java",
                "getFixed",
                "getFixed",
                Some(("p/A.java", "fixed ")),
            ),
            (
                "p/U.java",
                "getTold",
                "getTold",
                Some(("p/A.java", "told;")),
            ),
            (
                "p/U.java",
                "setShut",
                "setShut",
                Some(("p/A.java", "shut;")),
            ),
            (
                "p/U.java",
                "getOpen",
                "getOpen",
                Some(("p/A.java", "open;")),
            ),
        ],
    ),
    (
        "made lazily",
        r#"=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;

class A {
    @Getter(lazy = true) private final String text = "x".trim();
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getText();
    }
}
"#,
        &[(
            "p/U.java",
            "getText",
            "getText",
            Some(("p/A.java", "text ")),
        )],
    ),
    (
        "fluent",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter @Accessors(fluent = true)
class A {
    private int total;
    private boolean isOn;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.total();
        a.total(1);
        a.isOn();
    }
}
",
        &[
            ("p/U.java", "total()", "total", Some(("p/A.java", "total;"))),
            (
                "p/U.java",
                "total(1)",
                "total",
                Some(("p/A.java", "total;")),
            ),
            ("p/U.java", "isOn()", "isOn", Some(("p/A.java", "isOn;"))),
        ],
    ),
    (
        "fluent on the field, and chained",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter @Accessors(chain = true)
class A {
    @Accessors(fluent = true, chain = false) private int total;
    private int rest;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.setRest(1).getRest();
    }
}
",
        &[(
            "p/U.java",
            "setRest",
            "setRest",
            Some(("p/A.java", "rest;")),
        )],
    ),
    (
        "a prefix is not worked out",
        r#"=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Accessors(prefix = "m")
class A {
    private int mArea;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getArea();
    }
}
"#,
        &[("p/U.java", "getArea", "getArea", None)],
    ),
    (
        "several fields of one declaration",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int one, two = 2;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getOne();
        a.getTwo();
    }
}
",
        &[
            ("p/U.java", "getOne", "getOne", Some(("p/A.java", "one,"))),
            ("p/U.java", "getTwo", "getTwo", Some(("p/A.java", "two "))),
        ],
    ),
    (
        "inside the class, bare, behind this and from a class inside",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
    int f() { return getTotal() ; }
    int g() { return this.getTotal() + 1; }
    class In { int h() { return getTotal() + 2; } }
}
",
        &[
            (
                "p/A.java",
                "getTotal() ;",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/A.java",
                "getTotal() + 1",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/A.java",
                "getTotal() + 2",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
        ],
    ),
    (
        "from a class inside that has its own",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
    class In { int getTotal() { return 1; } int h() { return getTotal() + 2; } }
    @Getter class On { private int total; int h() { return getTotal() + 3; } }
}
",
        &[
            ("p/A.java", "getTotal() + 2", "getTotal", None),
            (
                "p/A.java",
                "getTotal() + 3",
                "getTotal",
                Some(("p/A.java", "total; ")),
            ),
        ],
    ),
    (
        "behind a field and a local",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    private A held;
    int f() { return held.getTotal(); }
    int g() { return this.held.getTotal() + 1; }
    int h() { A it = held; return it.getTotal() + 2; }
    int i() { return make().getTotal() + 3; }
    A make() { return held; }
}
",
        &[
            (
                "p/U.java",
                "getTotal();",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "getTotal() + 1",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "getTotal() + 2",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            ("p/U.java", "getTotal() + 3", "getTotal", None),
        ],
    ),
    (
        "named in full, and by a name of its own import",
        "=== p/A.java
package p;
@lombok.Getter
class A {
    private int total;
    @lombok.Setter private int rest;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setRest(1);
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "setRest",
                "setRest",
                Some(("p/A.java", "rest;")),
            ),
        ],
    ),
    (
        "another library's annotation of the name",
        "=== other/Getter.java
package other;
public @interface Getter { }
=== p/A.java
package p;
import lombok.Setter;
import other.Getter;
@Getter @Setter
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setTotal(1);
    }
}
",
        &[
            ("p/U.java", "getTotal", "getTotal", None),
            (
                "p/U.java",
                "setTotal",
                "setTotal",
                Some(("p/A.java", "total;")),
            ),
        ],
    ),
    (
        "a style that the settings ask for is not worked out",
        "=== lombok.config
config.stopBubbling = true
lombok.accessors.fluent = true
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.total();
    }
}
",
        &[("p/U.java", "total", "total", None)],
    ),
    (
        "settings that are not known",
        "=== lombok.config
config.stopBubbling = true
import other.config
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
    }
}
",
        &[("p/U.java", "getTotal", "getTotal", None)],
    ),
    (
        "no accessor of a private level is inherited",
        "=== p/Base.java
package p;
import lombok.*;
import lombok.experimental.*;
class Base { @Getter(AccessLevel.PRIVATE) private int total; }
=== p/A.java
package p;
class A extends Base { }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
    }
}
",
        &[("p/U.java", "getTotal", "getTotal", None)],
    ),
    (
        "no setter of a final field",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Data
class A {
    private final int total = 1;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTotal();
        a.setTotal(2);
    }
}
",
        &[
            (
                "p/U.java",
                "getTotal",
                "getTotal",
                Some(("p/A.java", "total ")),
            ),
            ("p/U.java", "setTotal", "setTotal", None),
        ],
    ),
    (
        "behind what is made, cast, or held by a 'var' that is made",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
}
=== p/U.java
package p;
class U {
    int f() { return new A().getTotal(); }
    int g(Object o) { return ((A) o).getTotal() + 1; }
    int h() { var it = new A(); return it.getTotal() + 2; }
    int i() { var it = make(); return it.getTotal() + 3; }
    A make() { return new A(); }
}
",
        &[
            (
                "p/U.java",
                "getTotal();",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "getTotal() + 1",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "getTotal() + 2",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            ("p/U.java", "getTotal() + 3", "getTotal", None),
        ],
    ),
    (
        "a written one that differs in case keeps Lombok from writing it",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter
class A extends B {
    private int code;
    public int getcode() { return 1; }
    public void SETCODE(int code) { }
}
class B {
    public int getCode() { return 2; }
    public void setCode(int code) { }
}
@Getter class Other { private int one; }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getCode();
        a.setCode(1);
    }
}
",
        &[
            ("p/U.java", "getCode()", "getCode", None),
            ("p/U.java", "setCode(1)", "setCode", None),
        ],
    ),
    (
        "a written one by another name that a boolean's may have keeps Lombok from writing it",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter
class A extends B {
    private boolean on;
    private boolean isOff;
    private Boolean old;
    public boolean getOn() { return true; }
    public void setIsOff(boolean off) { }
    public boolean isOld() { return true; }
}
class B {
    public boolean isOn() { return true; }
    public void setOff(boolean off) { }
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.isOn();
        a.setOff(true);
        a.getOld();
    }
}
",
        &[
            ("p/U.java", "isOn()", "isOn", None),
            ("p/U.java", "setOff(true)", "setOff", None),
            ("p/U.java", "getOld()", "getOld", Some(("p/A.java", "old;"))),
        ],
    ),
    (
        "a fluent one beside written ones",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter @Setter @Accessors(fluent = true)
class A extends B {
    private int two;
    public int two(int by) { return by; }
    private int tri;
    public int Tri() { return 2; }
}
class B {
    public int tri() { return 1; }
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.two();
        a.two(1);
        a.tri();
    }
}
",
        &[
            ("p/U.java", "two()", "two", Some(("p/A.java", "two;"))),
            ("p/U.java", "two(1)", "two", None),
            ("p/U.java", "tri()", "tri", None),
        ],
    ),
    (
        "a level that does not reach the call",
        "=== q/B.java
package q;
public class B {
    public int getTwo(int... by) { return 1; }
    public int getTri(int... by) { return 1; }
    public void setFour(long four) { }
}
=== q/A.java
package q;
import lombok.*;
import lombok.experimental.*;
public class A extends B {
    @Getter(AccessLevel.PACKAGE) private int two;
    @Getter(AccessLevel.PROTECTED) private int tri;
    @Setter(AccessLevel.PRIVATE) private int four;
}
=== p/U.java
package p;
import q.A;
class U {
    void u(A a) {
        a.getTwo();
        a.getTri();
        a.setFour(1);
    }
}
",
        &[
            ("p/U.java", "getTwo", "getTwo", None),
            ("p/U.java", "getTri", "getTri", None),
            ("p/U.java", "setFour", "setFour", None),
        ],
    ),
    (
        "a level that reaches it",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;

class A {
    @Getter(AccessLevel.PACKAGE) private int two;
    @Getter(AccessLevel.PROTECTED) private int tri;
    @Getter(AccessLevel.PRIVATE) private int four;
    int f() { return getFour(); }
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getTwo();
        a.getTri();
    }
}
",
        &[
            ("p/U.java", "getTwo", "getTwo", Some(("p/A.java", "two;"))),
            ("p/U.java", "getTri", "getTri", Some(("p/A.java", "tri;"))),
            (
                "p/A.java",
                "getFour()",
                "getFour",
                Some(("p/A.java", "four;")),
            ),
        ],
    ),
    (
        "a level seen from a class inside, below a class of another package",
        "=== q/B.java
package q;
import lombok.*;
import lombok.experimental.*;
public class B {
    @Getter(AccessLevel.PACKAGE) private int two;
    @Getter(AccessLevel.PROTECTED) private int tri;
}
=== p/U.java
package p;
import q.B;
class U {
    int getTwo() { return 1; }
    int getTri() { return 1; }
    class In extends B {
        int f() { return getTwo() + 1; }
        int g() { return getTri() + 2; }
        int h() { return this.getTri() + 3; }
    }
}
",
        &[
            ("p/U.java", "getTwo() + 1", "getTwo", None),
            (
                "p/U.java",
                "getTri() + 2",
                "getTri",
                Some(("q/B.java", "tri;")),
            ),
            (
                "p/U.java",
                "getTri() + 3",
                "getTri",
                Some(("q/B.java", "tri;")),
            ),
        ],
    ),
    (
        "no setter where another type's stands above",
        r#"=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter
class A extends B {
    private int code;
    private int free;
}
class B {
    public void setCode(String code) { }
    public void setFree(int one, int two) { }
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.setCode("x");
        a.setCode(1);
        a.setFree(1);
    }
}
"#,
        &[
            ("p/U.java", r#"setCode("x")"#, "setCode", None),
            ("p/U.java", "setCode(1)", "setCode", None),
            (
                "p/U.java",
                "setFree",
                "setFree",
                Some(("p/A.java", "free;")),
            ),
        ],
    ),
    (
        "no setter where Lombok writes one of another type above",
        r#"=== p/B.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter
class B { private int code; }
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter
class A extends B {
    private String code;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.setCode("x");
        a.setCode(1);
    }
}
"#,
        &[
            ("p/U.java", r#"setCode("x")"#, "setCode", None),
            ("p/U.java", "setCode(1)", "setCode", None),
        ],
    ),
    (
        "an annotation of the view by the same name",
        "=== p/A.java
package p;
import lombok.*;
@Setter
class A extends B {
    @Getter private int code;
    @interface Getter { }
}
class B { public int getCode() { return 1; } }
class C extends A {
    @Getter private int code;
}
@Getter
class D extends B {
    private int code;
    @interface Getter { }
}
=== p/U.java
package p;
class U {
    void u(A a, C c, D d) {
        a.setCode(1);
        a.getCode();
        c.getCode();
        d.getCode();
    }
}
",
        &[
            (
                "p/U.java",
                "setCode(1)",
                "setCode",
                Some((
                    "p/A.java",
                    "code;
    @interface Getter { }
}
c",
                )),
            ),
            (
                "p/U.java",
                "getCode();
        c",
                "getCode",
                None,
            ),
            (
                "p/U.java",
                "getCode();
        d",
                "getCode",
                None,
            ),
            (
                "p/U.java",
                "getCode();
    }",
                "getCode",
                None,
            ),
        ],
    ),
    (
        "a setter below what the view does not have",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter
class A implements java.io.Serializable { private int one; }
@Setter
class C extends java.util.ArrayList<String> { private int two; }
=== p/U.java
package p;
class U {
    void u(A a, C c) {
        a.setOne(1);
        c.setTwo(2);
    }
}
",
        &[
            ("p/U.java", "setOne", "setOne", Some(("p/A.java", "one;"))),
            ("p/U.java", "setTwo", "setTwo", None),
        ],
    ),
    (
        "from a class below what the view does not have",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A {
    private int total;
}
=== p/U.java
package p;
class U extends java.util.ArrayList<String> {
    private A held;
    int f(A a) { return a.getTotal() + 1; }
    int g() { return this.held.getTotal() + 2; }
}
",
        &[
            (
                "p/U.java",
                "getTotal() + 1",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
            (
                "p/U.java",
                "getTotal() + 2",
                "getTotal",
                Some(("p/A.java", "total;")),
            ),
        ],
    ),
    (
        "two fields of one name but for case or 'is'",
        "=== p/B.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class B {
    private boolean on;
    private int total;
}
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A extends B {
    private boolean on;
    private boolean isOn;
    private int total;
    private int Total;
}
=== p/U.java
package p;
class U {
    void u(A a) {
        a.isOn();
        a.getTotal();
    }
}
",
        &[
            ("p/U.java", "isOn", "isOn", None),
            ("p/U.java", "getTotal", "getTotal", None),
        ],
    ),
    (
        "`@Value` has getters, and a class with what is not worked out ends the way up",
        r#"=== p/B.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class B { private int code; }
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
import lombok.experimental.Delegate;
@Value
class A extends B { int code; }
@Getter @Accessors(prefix = "m")
class C extends B { private int mCode; }
class D extends B { @Delegate private E e; }
class E { public int getCode() { return 1; } }
@Getter
class F {
    private int code;
    @Value class In {
        int code;
        int f() { return getCode(); }
    }
}
=== p/U.java
package p;
class U {
    void u(A a, C c, D d) {
        a.getCode();
        c.getCode();
        d.getCode();
    }
}
"#,
        &[
            (
                "p/U.java",
                "getCode();
        c",
                "getCode",
                Some(("p/A.java", "code; }")),
            ),
            (
                "p/U.java",
                "getCode();
        d",
                "getCode",
                None,
            ),
            (
                "p/U.java",
                "getCode();
    }",
                "getCode",
                None,
            ),
            (
                "p/A.java",
                "getCode(); }
",
                "getCode",
                Some((
                    "p/A.java",
                    "code;
        int f",
                )),
            ),
        ],
    ),
    (
        "no setter of a field that Lombok makes final",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter @FieldDefaults(makeFinal = true)
class A extends B {
    int code = 1;
}
class B { public void setCode(int code) { } }
@Value @Setter
class C extends B { int code = 1; }
=== p/U.java
package p;
class U {
    void u(A a, C c) {
        a.setCode(1);
        c.setCode(2);
    }
}
",
        &[
            ("p/U.java", "setCode(1)", "setCode", None),
            ("p/U.java", "setCode(2)", "setCode", None),
        ],
    ),
    (
        "a setting that names it otherwise: lombok.getter.noIsPrefix = true",
        "=== lombok.config
config.stopBubbling = true
lombok.getter.noIsPrefix = true
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A extends B {
    private boolean on;
}
class B { public int isOn() { return 1; } }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.isOn();
    }
}
",
        &[("p/U.java", "isOn", "isOn", None)],
    ),
    (
        "a setting that names it otherwise: lombok.accessors.capitalization = beanspec",
        "=== lombok.config
config.stopBubbling = true
lombok.accessors.capitalization = beanspec
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class A extends B {
    private int aB;
}
class B { public int getAB() { return 1; } }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getAB();
    }
}
",
        &[("p/U.java", "getAB", "getAB", None)],
    ),
    (
        "a setting that makes the field final",
        "=== lombok.config
config.stopBubbling = true
lombok.fieldDefaults.defaultFinal = true
=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter
class A extends B {
    int code = 1;
}
class B { public void setCode(int code) { } }
@Getter class Other { private int one; }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.setCode(1);
    }
}
",
        &[("p/U.java", "setCode", "setCode", None)],
    ),
    (
        "other type arguments than the class of the view takes, below what the view does not have",
        "=== p/Entry.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class Entry {
    private String key;
}
=== p/U.java
package p;
class U extends java.util.HashMap<String, String> {
    private Entry<String, String> held;
    void u(Entry<String, String> e) {
        e.getKey();
        held.getKey();
        Entry<String, String> x = e;
        x.getKey();
        ((Entry<String, String>) x).getKey();
    }
}
",
        &[
            (
                "p/U.java",
                "getKey();
        held",
                "getKey",
                None,
            ),
            (
                "p/U.java",
                "getKey();
        Entry",
                "getKey",
                None,
            ),
            (
                "p/U.java",
                "getKey();
        ((",
                "getKey",
                None,
            ),
            (
                "p/U.java",
                "getKey();
    }",
                "getKey",
                None,
            ),
        ],
    ),
    (
        "as many type arguments as the class of the view takes, below what the view does not have",
        "=== p/Pair.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class Pair<K extends Comparable<K>, V> {
    private K key;
}
=== p/U.java
package p;
class U extends java.util.HashMap<String, String> {
    private Pair<String, java.util.Map<String, V>> held;
    void u(Pair<String, String> e, Pair raw) {
        e.getKey();
        held.getKey();
        raw.getKey();
        var made = new Pair<>();
        made.getKey();
    }
    class V { }
}
",
        &[
            (
                "p/U.java",
                "getKey();
        held",
                "getKey",
                Some(("p/Pair.java", "key;")),
            ),
            (
                "p/U.java",
                "getKey();
        raw",
                "getKey",
                Some(("p/Pair.java", "key;")),
            ),
            (
                "p/U.java",
                "getKey();
        var",
                "getKey",
                Some(("p/Pair.java", "key;")),
            ),
            (
                "p/U.java",
                "getKey();
    }",
                "getKey",
                Some(("p/Pair.java", "key;")),
            ),
        ],
    ),
    (
        "no setter of a final field, with nothing above that stops one",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@Setter @FieldDefaults(makeFinal = true)
class A {
    int code = 1;
}
@Value @Setter
class C { int code = 1; }
@Setter
class D { int only = 1; }
=== p/U.java
package p;
class U {
    void u(A a, C c, D d) {
        a.setCode(1);
        c.setCode(2);
        d.setOnly(3);
    }
}
",
        &[
            ("p/U.java", "setCode(1)", "setCode", None),
            ("p/U.java", "setCode(2)", "setCode", None),
            (
                "p/U.java",
                "setOnly(3)",
                "setOnly",
                Some(("p/A.java", "only ")),
            ),
        ],
    ),
    (
        "an annotation of the name that a library outside the view has",
        "=== p/A.java
package p;
import lombok.Setter;
import other.Getter;
@Getter @Setter
class A { private int code; }
=== p/U.java
package p;
class U {
    void u(A a) {
        a.getCode();
        a.setCode(1);
    }
}
",
        &[
            ("p/U.java", "getCode", "getCode", None),
            (
                "p/U.java",
                "setCode",
                "setCode",
                Some(("p/A.java", "code;")),
            ),
        ],
    ),
    (
        "type arguments left out by `<>`, where the class of the view takes none, below what the view does not have",
        r#"=== p/SimpleEntry.java
package p;
import lombok.*;
import lombok.experimental.*;
@Getter
class SimpleEntry {
    private String key;
}
=== p/U.java
package p;
class U extends java.util.HashMap<String, String> {
    void u() {
        new SimpleEntry<>("a", "b").getKey();
        var made = new SimpleEntry<>("a", "b");
        made.getKey();
    }
}
"#,
        &[
            (
                "p/U.java",
                "getKey();
        var",
                "getKey",
                None,
            ),
            (
                "p/U.java",
                "getKey();
    }",
                "getKey",
                None,
            ),
        ],
    ),
    (
        "`@Value`: a level of its own, none, and an annotation of the name on a field",
        "=== p/A.java
package p;
import lombok.*;
@Value
class A {
    int code;
    boolean isOn;
    static int all;
    @Getter(AccessLevel.NONE) int none;
}
@Getter
class S {
    @other.Value int plain;
}
=== other/Value.java
package other;
public @interface Value { }
=== p/U.java
package p;
class U {
    void u(A a, S s) {
        a.getCode();
        a.isOn();
        a.getAll();
        a.getNone();
        s.getPlain();
    }
}
",
        &[
            (
                "p/U.java",
                "getCode",
                "getCode",
                Some(("p/A.java", "code;")),
            ),
            ("p/U.java", "isOn", "isOn", Some(("p/A.java", "isOn;"))),
            ("p/U.java", "getAll", "getAll", None),
            ("p/U.java", "getNone", "getNone", None),
            (
                "p/U.java",
                "getPlain",
                "getPlain",
                Some(("p/A.java", "plain;")),
            ),
        ],
    ),
    (
        "`@With`: by the field or the class, of a boolean, written, static, and of a field that may have a value",
        "=== p/A.java
package p;
import lombok.*;
import lombok.experimental.*;
@With @AllArgsConstructor
class A {
    int code;
    boolean isOn;
    static int all;
    int own;
    final int fixed = 1;
    A withOwn(int own) { return this; }
}
@Value
class V {
    @With int only;
    @With int set = 1;
    int other;
}
@AllArgsConstructor
class F {
    @With @Accessors(fluent = true) int way;
    @With static int some;
}
=== p/U.java
package p;
class U {
    void u(A a, V v, F f) {
        a.withCode(1);
        a.withOn(true);
        a.withAll(2);
        a.withOwn(3);
        a.withFixed(4);
        v.withOnly(5);
        v.withSet(8);
        v.withOther(6);
        f.withWay(7);
        f.withSome(9);
    }
}
",
        &[
            (
                "p/U.java",
                "withCode",
                "withCode",
                Some(("p/A.java", "code;")),
            ),
            ("p/U.java", "withOn(", "withOn", Some(("p/A.java", "isOn;"))),
            ("p/U.java", "withAll", "withAll", None),
            ("p/U.java", "withOwn", "withOwn", None),
            ("p/U.java", "withFixed", "withFixed", None),
            (
                "p/U.java",
                "withOnly",
                "withOnly",
                Some(("p/A.java", "only;")),
            ),
            ("p/U.java", "withSet", "withSet", None),
            ("p/U.java", "withOther", "withOther", None),
            ("p/U.java", "withSome", "withSome", None),
            ("p/U.java", "withWay", "withWay", Some(("p/A.java", "way;"))),
        ],
    ),
];

/// What the definition of a call leads to by generated code, where that is not what is expected.
pub(super) fn unlike(
    world: &mut World,
    files: &str,
    (path, call, name, field): (&str, &str, &str, Option<(&str, &str)>),
) -> Option<String> {
    let at = world.text(path).find(call).unwrap();
    let expected = field.map(|(path, field)| {
        let text = world.text(path);
        let before = &text[..text.find(field).unwrap()];
        let line = before.matches('\n').count();
        let column = before.rsplit('\n').next().map_or(0, str::len);
        format!("{path}:{line}:{column}")
    });
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    let answer = world.def(path, u32::try_from(at).unwrap(), &cache);
    // What is only led to is likely, and the answer never whole.
    let led = answer.likely_definition().iter();
    let mut led = led.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
    let found = led.next().map(|hit| {
        let start = hit.location.range.start();
        let uri = hit.location.uri.to_string();
        let path = files.lines().filter_map(|line| line.strip_prefix("=== "));
        let path = path.max_by_key(|path| usize::from(uri.ends_with(path)));
        format!("{}:{}:{}", path.unwrap(), start.line(), start.column())
    });
    let whole = found.is_some()
        && (answer.complete() || answer.possible().len() != 1 || !answer.exact().is_empty());
    (found != expected || whole)
        .then(|| format!("`{name}` of `{call}`: {found:?}, not {expected:?}; {answer:?}"))
}

#[test]
fn should_lead_to_the_field_as_likely_when_a_call_is_of_an_accessor_that_lombok_writes() {
    let mut all = Vec::new();
    for (shows, files, asked) in CASES {
        // given
        let mut world = view(files);
        for &asked in asked {
            // when
            let found = unlike(&mut world, files, asked);
            // then
            all.extend(found.map(|words| format!("{shows}: {words}")));
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

#[test]
fn should_describe_the_field_and_say_whose_the_method_is_when_a_call_of_an_accessor_is_hovered() {
    // given
    let (_, files, _) = CASES[0];
    let mut world = view(files);
    for (call, signature, says) in [
        (
            "getTotal()",
            "private int total",
            "Lombok's getter of `total`, from `@Getter`",
        ),
        (
            "setDone(",
            "private boolean isDone",
            "Lombok's setter of `isDone`, from `@Setter`",
        ),
    ] {
        let at = u32::try_from(world.text("p/U.java").find(call).unwrap()).unwrap();
        // when
        let hover = world.hover_config("p/U.java", at, &QueryConfig::default());
        // then
        let described: Vec<&str> = hover
            .declarations
            .iter()
            .map(|d| d.signature.as_str())
            .collect();
        assert_eq!(described, [signature], "{call}");
        assert_eq!(
            hover.status_line(),
            format!("likely, not proved: member may be generated ({says})"),
        );
        assert!(hover.references.is_none(), "{call}");
    }
}

#[test]
fn should_say_that_a_type_above_was_not_read_when_one_was_not() {
    let unread = ", a type above not read";
    for (class, user, says) in [
        ("@Getter class A", "class U", ""),
        (
            "@Getter class A",
            "class U extends java.util.ArrayList<String>",
            unread,
        ),
        (
            "@Getter class A extends java.util.ArrayList<String>",
            "class U",
            unread,
        ),
        (
            "@Getter class A implements java.io.Serializable",
            "class U",
            unread,
        ),
        // what Lombok may add is no type above, and no annotation
        ("@Getter @Builder class A", "class U", ""),
        ("@Getter @With class A", "class U", ""),
        (
            "@Getter @lombok.experimental.FieldNameConstants class A",
            "class U",
            "",
        ),
        (
            "@Getter class A",
            "@Builder class U",
            ", a type that Lombok may add not ruled out",
        ),
        (
            "@Getter class A",
            "@Builder class U implements java.io.Serializable",
            unread,
        ),
    ] {
        // given
        let mut world = view(&format!(
            "=== p/A.java
package p;
import lombok.*;
{class} {{ private int total; }}
             === p/U.java
package p;
import lombok.*;
{user} {{ int u(A a) {{ return a.getTotal(); }} }}
"
        ));
        let at = u32::try_from(world.text("p/U.java").find("getTotal").unwrap()).unwrap();
        // when
        let hover = world.hover_config("p/U.java", at, &QueryConfig::default());
        // then
        assert_eq!(
            hover.status_line(),
            format!(
                "likely, not proved: member may be generated (Lombok's getter of `total`, from `@Getter`{says})"
            ),
            "{class}, {user}"
        );
    }
}

/// Random programs whose accessors have rivals everywhere: written, inherited, of another class or level, in packages apart.
/// `tests/fixtures/javac/accessors.txt` holds them with what javac with Lombok 1.18.38 binds each call to, by
/// `tools/javac-bindings/CorpusBindings.java`: the field of the accessor, or `-` for anything else. A call that it cannot bind is
/// left out.
#[test]
fn should_lead_to_no_other_field_when_a_random_program_has_rivals_of_an_accessor() {
    // given
    let recorded = include_str!("../fixtures/javac/accessors.txt");
    let (mut right, mut wrong) = (0, Vec::new());
    for program in recorded.split("##### ").skip(1) {
        let (name, rest) = program.split_once('\n').unwrap();
        let (files, says) = rest.split_once("=== javac\n").unwrap();
        let mut world = view(files);
        let cache = QueryCache::new(jfl_composition::languages::resolvers());
        for line in says.lines() {
            let (site, field) = line.split_once(' ').unwrap();
            let (path, at) = site.rsplit_once(':').unwrap();
            // when
            let answer = world.def(path, at.parse().unwrap(), &cache);
            // then
            let led = answer.likely_definition().iter();
            let mut led = led.filter(|hit| hit.why.reason() == Reason::GeneratedMember);
            let Some(hit) = led.next() else { continue };
            let start = hit.location.range.start();
            let (of, offset) = field.rsplit_once(':').unwrap_or((path, "0"));
            let before = world.text(of).get(..offset.parse().unwrap()).unwrap();
            let line = before.matches('\n').count();
            let column = before.len() - before.rfind('\n').map_or(0, |end| end + 1);
            let found = (start.line() as usize, start.column() as usize);
            if hit.location.uri.to_string().ends_with(of) && found == (line, column) {
                right += 1;
            } else {
                wrong.push(format!(
                    "{name} {site}: {found:?} of {}, not {field}",
                    hit.location.uri
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(right, 238, "the calls that lead to their field");
}
