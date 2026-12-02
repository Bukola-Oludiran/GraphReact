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


inputs = [[(1, 4, 5, 6, 1, 4)], [(1, 4, 5, 6)], [(2, 3, 4, 5, 6)], [()], [(1,)], [(1, 2, 3, 4, 5, 6, 7, 8, 9, 10)], [(1, 1, 1, 1, 1, 1, 1, 1, 1, 2)], [(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1)], [(1, 2, 3.14, 4, 5, 6, 7, 8, 9, 10, 1, 2, 3.14, 4, 5, 6, 7, 8, 9, 10)], [(1, 'a', True, 3.14)], [(7, 8, 37, 3, -71, -36)], [(7, 9, 37, 3, -71, -36)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 1, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 3, 1)], [(0, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6)], [(61, 1, 34, -53, -71, False)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 8, 7, 6, 5, 4, 3, 2, 1, 6)], [(10, 9, 8, 6, 5, 4, 3, 2, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 2)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 9, 8, 7, 6, 5, 4, 2, 1, 6)], [(1, 2, 3.14, 4, 5, 6, 7, 8, 9, 10, 1, 2, 3.14, 4, 5, 6, 8, 9, 10)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 6)], [(10, 9, 8, 7, 6, 5, 6, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 3, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 8, 7, 6, 5, 4, 3, 2, 1, 6, 3)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 10, 8, 7, 6, 5, 4, 3, 2, 0, 1, 6, 3)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 3, 1, 6)], [(0, 1, 1)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 10, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1)], [(0, 1, 0)], [(1, 0)], [(10, 9, 7, 6, 5, 4, 3, 2, 1, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6)], [(6, 8, 8, 37, 3, -71, -36)], [(1, 2, 3.14, 4, 5, 6, 7, 8, 9, 10, 1, 2, 3.14, 4, 5, 6, 9, 10)], [(6, 0, 1, 1)], [(1, 0, 1, 1)], [(7, 8, 3, -71, -36)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 9, 8, 7, 6, 4, 3, 2, 1, 6)], [(6, 0, 1, 1, 1)], [(10, 9, 8, 6, 5, 4, 3, 2, 1, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 3)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 3, 1, 9)], [(6, 0, 1, 1, 1, 1)], [(1, 2, 0, 1, 1)], [(10, 1)], [(10, 9, 9, 6, 5, 4, 3, 2, 1, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6)], [(5, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 6, 10, 9, 8, 7, 6, 5, 4, 3, 3, 1, 7)], [(10, 9, 8, 7, 6, 5, 4, 3, 2, 61, 10, 9, 8, 7, 6, 5, 4, 2, 1, 6, 6)], [(10, 7, 7, 1)], [(1, 0, 1, 1, 1)]]
results = [False, True, True, True, True, True, False, False, False, False, False, True, True, False, False, False, True, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, False, False, False, False, False, False, True, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(check_distinct(*inp), exp, 0)
