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


inputs = [[[3, 2, 1]], [[1, 2, 3]], [[2, 1, 4]], [[2, 1, 4, 2, 6, 1, 8, 2, 10, 1, 12]], [[2, 7, 4, 9, 6, 12, 8]], [[2, 1, 4, 6, 8, 2, 10, 12]], [[1, 2, 3, 4, 5, 6]], [[1, 2, 4, 6, 8, 10, 12]], [[1, 3, 5, 7, 9, 11, 13]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 9]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 11, 13]], [[1]], [[2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22]], [[3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29]], [[1, 2, 4, 6, 2, 10, 12]], [[2, 1, 4, 3, 7, 6, 5, 8, 7, 10, 9]], [[2, 10]], [[2, 1, 4, 3, 6, 5, 8, 7, 8, 10, 11, 13]], [[2, 7, 4, 9, 20, 6, 12, 8, 2, 2]], [[3, 11, 10, 11, 10]], [[2, 1, 4, 3, 6, 5, 9, 8, 7, 8, 10, 11, 13, 10]], [[1, 2, 4, 6, 21, 2, 10, 12]], [[1, 4, 3, 6, 5, 8, 7, 8, 10, 11, 13, 3]], [[2, 7, 5, 9, 6, 12, 8, 12]], [[2, 7, 4, 9, 20, 6, 12, 8, 2, 2, 4, 4]], [[1, 10]], [[1, 2, 4, 8, 10, 12, 8]], [[2, 7, 5, 4, 9, 20, 6, 12, 8, 2, 2]], [[1, 2, 3, 0, 4, 5, 6, 5, 2]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 2, 2]], [[18, 1, 2, 4, 6, 8, 9, 12]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 11, 13, 2, 8]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 7, 2, 2]], [[1, 2, 4, 6, 2, 10, 9]], [[1, 2, 8, 4, 6, 2, 10, 9, 4]], [[2]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 11, 13, 2, 8, 6]], [[1, 2, 4, 22, 6, 8, 10, 12, 18, 6]], [[2, 1, 4, 3, 6, 5, 9, 8, 7, 8, 10, 11, 13, 10, 6]], [[2, 1, 4, 3, 6, 5, 8, 10, 11, 13]], [[1, 2, 4, 6, 10, 9]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 7, 2, 7]], [[9]], [[1, 7, 2, 4, 22, 6, 8, 10, 12, 18, 6]], [[1, 1, 4, 3, 6, 5, 8, 7, 10, 11, 13, 2, 8, 6, 1, 2]], [[3, 11, 10, 11, 10, 10]], [[2, 7, 4, 9, 20, 6, 12, 8, 2, 2, 7]], [[1, 2, 4, 6, 2, 10, 12, 1]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 11, 2, 8, 6]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 9, 6]], [[7, 2]], [[2, 4, 2, 10, 12, 1]], [[1, 3, 5, 7, 9, 11, 0]], [[1, 2, 4, 6, 21, 2, 10, 12, 1]], [[2, 7, 5, 9, 22, 8, 12]], [[3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 29]], [[2, 1, 4, 2, 6, 1, 8, 10, 1, 12, 1]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 7, 2, 2, 7]], [[2, 1, 4, 3, 5, 8, 7, 10, 9]], [[6, 2, 6, 6]], [[2, 12, 7, 29, 4, 9, 20, 18, 6, 12, 8, 7, 2, 2, 13, 7]], [[25, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 7, 2, 2]], [[1, 3, 5, 7, 9, 11, 13, 13, 7]], [[2, 7, 5, 9, 22, 8, 12, 22, 2]], [[2, 7, 5, 4, 9, 20, 18, 6, 12, 8, 2, 2]], [[1, 2, 4, 6, 2, 10, 12, 10]], [[2, 1, 4, 3, 7, 6, 5, 8, 7, 8, 10, 9]], [[2, 1, 4, 3, 6, 5, 9, 8, 8, 10, 11, 13, 10]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 7, 2, 2, 7, 7]], [[1, 3, 5, 7, 9, 11]], [[6, 6, 6, 6]], [[2, 7, 5, 4, 9, 20, 13, 6, 12, 8, 2, 2]], [[2, 1, 4, 3, 6, 5, 8, 7, 10, 11, 13, 2, 12, 8]], [[2, 7, 5, 4, 9, 20, 18, 6, 12, 8, 2, 2, 2]], [[2, 7, 9, 12, 8, 13]], [[1, 2, 4, 6, 15, 2, 12, 10]], [[6, 6, 6, 6, 6]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 2, 2, 20]], [[1, 15, 4, 8, 10, 12, 8]], [[2, 1, 3, 6, 5, 9, 8, 4, 8, 11, 13, 10]], [[2, 2, 4, 6, 21, 2, 10, 12, 1]], [[18, 1, 2, 4, 6, 8, 9, 12, 8]], [[1, 2, 4, 6, 2, 10, 12, 10, 10]], [[2, 7, 5, 22, 9, 6, 13, 8, 12, 8]], [[19, 21, 2, 3, 0, 4, 5, 6, 5, 2]], [[]], [[2, 1, 4, 6, 8, 2, 10, 2, 12]], [[12, 7, 5, 9, 20, 18, 6, 12, 8, 7, 2, 2]], [[2, 1, 4, 3, 7, 6, 5, 8, 7, 29, 8, 9]], [[1, 3, 23, 7, 9, 11, 13]], [[2, 1, 4, 2, 6, 1, 8, 10, 1, 9, 12, 1, 9]], [[3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 20, 25, 27, 29]], [[1, 3, 5, 7, 9, 11, -1]], [[1, 3, 5, 9, 11, 13, 13, 7, 5, 7, 1]], [[2, 12, 7, 4, 9, 20, 18, 6, 12, 8, 7, 2, 7]], [[1, 2, 6, 4, 8, 10, 12, 8, 2]], [[1, 2, 7, 6, 4, 8, 10, 12, 8]], [[2, 1, 4, 3, 7, 6, 5, 8, 7, 10, 29, 9]], [[2, 4, 10, 12, 19, 19]], [[3, 11, 29, 10, 11, 10, 10]], [[2, 3, 4, 3, 6, 4, 5, 8, 7, 10, 9]], [[2, 1, 3, 6, 5, 9, 8, 8, 11, 13, 10, 10]], [[2, 1, 19, 3, 7, 6, 5, 8, 7, 29, 8, 9]], [[2, 7, 9, 12, 8, 12]], [[6, 6, 6, 6, 4, 6]], [[2, 4, 6, 2, 10]], [[1, 7, 4, 9, 20, 6, 12, 8, 2, 2]], [[1, 2, 4, 22, 6, 8, 10, 12, 18, 10]], [[2, 12, 7, 5, 4, 9, 20, 18, 6, 12, 8, 8, 2, 2]], [[2, 7, 5, 9, 22, 8, 27, 12, 22, 2]], [[2, 7, 5, 2, 4, 9, 20, 6, 12, 8, 2, 2]], [[6, 6, 6]], [[1, 6, 3, 5, 7, 9, 11, 0]], [[3, 11, 29, 10, 11, 10, 10, 10]]]
results = [False, False, True, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(even_position(*inp), exp, 0)
