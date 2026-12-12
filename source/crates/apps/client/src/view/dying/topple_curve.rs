/// The angle a felled drawing lies at from upright, by the seconds since its fall: from upright
/// at `velocity` radians a second, its speed growing by `acceleration` each second, to `limit`,
/// where it bounces back at `bounce` of its speed and falls again by the same acceleration, until
/// the speed it bounces at is below `rest`, as Zero Hour's `ToppleUpdate` fells a tree
/// (crush-and-topple.md, A fall's curve is closed between its bounces).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ToppleCurve {
    pub(crate) velocity: f32,
    pub(crate) acceleration: f32,
    pub(crate) limit: f32,
    pub(crate) bounce: f32,
    pub(crate) rest: f32,
}

impl ToppleCurve {
    /// The most bounces a fall takes before it lies still: a bounce of all its speed would
    /// bounce forever, where one of 0.3 below 1 falls under a rest of 0.3 radians a second from
    /// any speed under 300 within its 6th.
    const MOST_BOUNCES: u32 = 32;

    /// Its angle `age` seconds after its fall: upright before it, `limit` once it lies still, and
    /// upright for ever of no speed and no acceleration, which never fall.
    pub(crate) fn angle(self, age: f32) -> f32 {
        let Self {
            velocity,
            acceleration,
            limit,
            bounce,
            rest,
        } = self;
        let age = age.max(0.0);
        // The time it reaches the limit, `v t + a t² / 2 = limit`, in the form of no cancellation
        // as the acceleration nears 0: 2 limit / (v + √(v² + 2 a limit)).
        let speed = (velocity * velocity + 2.0 * acceleration * limit).sqrt();
        if velocity + speed <= 0.0 {
            return 0.0;
        }
        let first = 2.0 * limit / (velocity + speed);
        if age < first {
            return velocity * age + 0.5 * acceleration * age * age;
        }
        // Each bounce rises at `up` and falls back to the limit after `2 up / a`, at `up`.
        let mut up = speed * bounce;
        let mut since = age - first;
        for _ in 0..Self::MOST_BOUNCES {
            if up < rest || acceleration <= 0.0 {
                break;
            }
            let back = 2.0 * up / acceleration;
            if since < back {
                return limit - up * since + 0.5 * acceleration * since * since;
            }
            since -= back;
            up *= bounce;
        }
        limit
    }
}
