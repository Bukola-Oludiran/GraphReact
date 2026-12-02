class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [[120, 35], [40, 20], [10, 8], [0, 0], [500, -50], [500, 0], [0, 500], [1, 0], [1, 1], [500, 500], [0, 501], [1, -1], [501, -50], [500, 1], [True, False], [501, 501], [False, True], [501, 0], [False, False], [501, 500], [0, 1], [500, 2], [502, 501], [1, 501], [1, 500], [1, -50], [2, 0], [1, -2], [2, 1], [502, -50], [2, -50], [503, 502], [73.15589926015126, 73.15589926015126], [503, 501], [73.15589926015126, 37.688172821388065], [2, -52], [504, 504], [501, 69], [503, 0], [69, 501], [504, 505], [0, 2], [502, 0], [2, 2], [502, 503], [500, 501], [73.99361665758236, 73.15589926015126], [504, 506], [37.688172821388065, 73.15589926015126], [3, -1], [504, 501], [502, 504], [506, 506], [502, 2], [38.526128276032885, 37.688172821388065], [54.35980990509703, 54.35980990509703], [503, 2], [503, -2], [506, 505], [2, 3], [3, -2], [503, 503], [502, 1], [1, 2], [69, 3], [0, 504], [504, 503], [502, 502], [501, -52], [504, 0], [73.99361665758236, 54.35980990509703], [4, -52], [507, 503], [507, 502], [505, 0], [5, -52], [507, 507], [507, 506], [505, 500], [1, 4], [0, 3], [69, -1], [501, 5], [69, 69], [38.526128276032885, 38.526128276032885], [4, -51], [54.35980990509703, 37.688172821388065], [0, -1], [507, 501], [506, 504], [True, True], [504, 2], [74.55187136846823, 73.99361665758236], [500, 505], [507, -52], [3, 501], [499, 500], [500, 502], [3, 500], [501, 499], [503, 4], [5, 5], [504, 5], [73.99361665758236, 73.99361665758236], [499, 1]]
results = [40, 19, 6, 13, -102, -18, 324, 2, 3, 829, 324, 1, -102, -16, 2, 831, 14, -18, 13, 829, 14, -14, 831, 512, 511, -49, 0, 0, 1, -102, -53, 833, 94, 831, 44, -55, 836, 99, -18, 693, 838, 14, -18, 3, 834, 831, 94, 840, 90, -2, 831, 836, 840, -14, 43, 66, -14, -21, 838, 4, -3, 835, -16, 4, -5, 326, 835, 833, -106, -18, 67, -59, 835, 834, -18, -61, 842, 840, 830, 6, 15, -11, -9, 87, 44, -58, 43, 12, 832, 837, 3, -14, 95, 837, -106, 548, 829, 832, 547, 827, -11, 4, -9, 95, -16]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(wind_chill(*inp), exp, 0)
