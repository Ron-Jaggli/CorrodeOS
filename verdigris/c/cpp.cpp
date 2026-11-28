/* C++ through Verdigris: a test program, not part of CorrodeOS. iostream,
 * std::string, the containers, a static object's constructor and
 * destructor, virtual calls and dynamic_cast, and exceptions thrown and
 * caught across frames, which on Windows x64 unwind through the SEH
 * tables (RtlLookupFunctionEntry, RtlVirtualUnwind, RtlUnwindEx). Each
 * check prints a line; the summary and the exit code are check.h's. */
#include <algorithm>
#include <cstdio>
#include <cstring>
#include <iostream>
#include <map>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

static int checks_run, checks_failed;
static void check(const char *name, bool ok) {
    checks_run++;
    if (!ok) checks_failed++;
    std::printf("%s %s\n", ok ? "ok  " : "FAIL", name);
}

struct Announce {
    int value;
    Announce() : value(42) {}
    ~Announce() { std::printf("static destructor ran\n"); }
};
static Announce announce;

struct Shape {
    virtual ~Shape() = default;
    virtual double area() const = 0;
};
struct Square : Shape {
    double side;
    explicit Square(double s) : side(s) {}
    double area() const override { return side * side; }
};
struct Circle : Shape {
    double r;
    explicit Circle(double radius) : r(radius) {}
    double area() const override { return 3.0 * r * r; }
};

struct Tracker {
    int &count;
    explicit Tracker(int &c) : count(c) { ++count; }
    ~Tracker() { --count; }
};

static int deep(int n, int &alive) {
    Tracker t(alive);
    if (n == 0) throw std::runtime_error("from the bottom");
    return deep(n - 1, alive) + 1;
}

int main() {
    check("a static object was constructed", announce.value == 42);

    std::string s = "patina";
    s += " on copper";
    check("std::string appends", s == "patina on copper" && s.size() == 16);

    std::ostringstream out;
    out << "x=" << 7 << ", y=" << 2.5 << ", " << std::hex << 255;
    check("ostringstream formats", out.str() == "x=7, y=2.5, ff");

    std::vector<int> v{5, 3, 9, 1, 7};
    std::sort(v.begin(), v.end());
    check("vector and sort", v == std::vector<int>({1, 3, 5, 7, 9}));

    std::map<std::string, int> m{{"kernel32", 48}, {"msvcrt", 83}};
    m["verdigris"] = 1;
    check("map inserts and finds", m.size() == 3 && m.at("msvcrt") == 83);

    std::vector<std::unique_ptr<Shape>> shapes;
    shapes.push_back(std::make_unique<Square>(2));
    shapes.push_back(std::make_unique<Circle>(1));
    double total = 0;
    for (auto &shape : shapes) total += shape->area();
    check("virtual calls", total == 7.0);
    check("dynamic_cast finds the type", dynamic_cast<Circle *>(shapes[1].get()) != nullptr &&
                                             dynamic_cast<Circle *>(shapes[0].get()) == nullptr);

    bool caught = false;
    try {
        throw std::invalid_argument("bad");
    } catch (const std::logic_error &e) {
        caught = std::strcmp(e.what(), "bad") == 0;
    }
    check("an exception is caught by its base class", caught);

    int alive = 0;
    std::string message;
    try {
        deep(20, alive);
    } catch (const std::exception &e) {
        message = e.what();
    }
    check("an exception crosses 21 frames", message == "from the bottom");
    check("and each frame's destructor ran", alive == 0);

    caught = false;
    try {
        std::vector<int> small(3);
        (void)small.at(10);
    } catch (const std::out_of_range &) {
        caught = true;
    }
    check("the library throws too (vector::at)", caught);

    std::cout << "cout: " << 123 << ' ' << "and endl" << std::endl;
    check("cout is good", std::cout.good());

    std::printf("cpp: %d of %d checks passed\n", checks_run - checks_failed, checks_run);
    return checks_failed;
}
