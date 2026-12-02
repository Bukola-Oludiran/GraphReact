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


inputs = [[[1, 2, 3]], [[15, 12, 13, 10]], [[0, 1, 2]], [[10, -5, 3, 7, -2]], [[10, -5, 3, 7, -2, -2]], [[10, -5, -5, 3, 7, -2]], [[10, -5, -5, 3, -2]], [[-2, 10, -5, 3, 7, -2]], [[-2, 10, -5, 3, 7, -3, -2]], [[10, -5, 3, -2]], [[-5, 3, 7, -2, -2]], [[10, 10, -5, 3, 7, -2, -2, 7]], [[-2, 10, -5, 3, 7, 7, -3, -2]], [[-5, 3, 7, 7, -2]], [[-5, -4, 3, 7, 7, -2]], [[-5, 3, 7, 7, -2, -2]], [[-6, 3, 7, 8, -2]], [[-2, -1, 10, -5, 3, 7, -1, -2]], [[10, 3, -5, 3, -2]], [[10, -5, 3, -6, -2]], [[10, -5, 9, 3, 7, -2, 7]], [[10, 10, -5, 3, 7, -2, -2]], [[10, -5, 3, 7, -2, -2, 7, -5]], [[-2, -5, -4, 3, 7, 7, -5, -2]], [[-5, -4, 3, 7, 3, -2]], [[-5, 3, 7, 7, -2, -2, 7]], [[-5, 3, 7, 7, -2, -4, -2]], [[10, -5, 9, 3, 7, -2, 7, 3]], [[9, 3, -5, 3, -2]], [[-5, 3, -2]], [[-5, -4, -5, 3, 7, 7, -2]], [[-5, -2]], [[9, 3, 7, 7, -2, -4, -2]], [[-5, -5, -6, 3, -2, -2]], [[-2, -1, 10, -5, 3, 7, -2, -1, -2]], [[10, -5, 3, 7, -2, 10]], [[10, -5, -5, -2, 3, -2]], [[-2, -5, 3]], [[-5, -3]], [[10, 3, -5, 3, 3, -2]], [[10, -5, 3, 7, -2, 7, -2]], [[-2, -5, -4, 3, 7, 7, -3, -5, -2]], [[-5, 3, 8, 7]], [[10, -5, 3, 8, -2]], [[10, -4, 3, 7, -2, 10]], [[-2, 10, -5, 3, 7, 7, -3, -2, -5]], [[10, -5, -5, 3, 7, -2, -2]], [[-2, 10, -5, 3, -1, 9, 7, -3, -2, -5]], [[-5, -5, -6, 3, -2, -2, -2, -2]], [[9, 3, 9, -5, 3, -2]], [[10, -5, -3, 7, -2, -2]], [[9, 10, 3, 7, -2, -4, -2]], [[-3]], [[-5, 3, 7, -2, -2, -5]], [[10, 3, -5, 3, -3]], [[10, 11, -5, 3, 7, -2]], [[-5, 3, 3, -2]], [[10, -5, 7, 3, -6, -2]], [[-5, -4, -3]], [[10, 11, 3, 7, -2]], [[-5, 8, -5, 3, 7, 7, -2]], [[8, 3, 12, 9, -5, 3, -2]], [[9, 3, 3, -2]], [[10, -5, -3, 11, -2, -2, 7]], [[11, -2, 10, 3, -1, 9, 7, -3, -2, -5]], [[-5, 3, 7, -1, -2, -4, -2]], [[10, -5, 3, -1, 9, 7, -3, -2, -5, 7]], [[9, 10, 3, 7, -2, -4, -2, -2]], [[-5, -2, 3, -2, 7, -2, -2]], [[9, 3, 9, -5, 3, -2, 9]], [[10, -5, 6, 7, -5]], [[10, -5, -5, 3, 7, -2, -1, -2]], [[10, -5, -5, 3, 7]], [[-5, 3, 7, -1, -2, 8, -4, -2]], [[-2, -1, 10, -5, 3, 7, -2, -1, -2, 10]], [[-2, -5, 3, 7, 7, -3, -2, -5]], [[10, -5, -5, 3, 7, -2, -2, -2]], [[9, 7, 7, -2, -4, -2]], [[10, 10, 3, 7, -2, -2, 7]], [[-2, 10, -4, 3, -1, 9, 6, -3, -2, -5]], [[-2, 10, -5, 3, 7]], [[-5, 3, 7, 7, 6, -2, -2, 7, 7]], [[6, -5, -2]], [[-5, -3, -3]], [[-2, 10, -4, 3, -1, 9, 6, -3, -2, -5, -4]], [[10, -5, 9, 3, -2, 7, 10]], [[9, 3, -5, -2]], [[10, -5, 3, 7, -2, 7]], [[-2, 10, -5, 7]], [[10, -5, 9, 3, 7, -2, -4, 7]], [[-4]], [[-5]], [[10, 7, -5, 3, 7, -2, 7, -5, -2]], [[10, -3, 9, 3, 7, -2, 7, 3]], [[10, -5, 3, 7]], [[10, -4, 3, 7, -2, 10, 7, -2]], [[10, 10, -5, 3, 7, -2, -2, 3]], [[-5, -1, -5, 3, 7, 7, -2]], [[10, -5, 9, 3, 6, -2, 7, 3, 3]], [[10, -5, 3, 7, -2, 10, 7, -2]], [[-2, -1, 10, -5, 3, 7, -2, -1, -2, 10, -2]], [[10, -5, -2, 3, 8, 10]], [[10, -3, 9, 3, 7, -2, -3, 7, 3, -2]], [[]]]
results = [6, 50, 3, 13, 11, 8, 1, 11, 8, 6, 1, 28, 15, 10, 6, 8, 10, 9, 9, 0, 29, 21, 13, -1, 2, 15, 4, 32, 8, -4, 1, -7, 18, -17, 7, 23, -1, -4, -8, 12, 18, -4, 13, 14, 24, 10, 6, 11, -21, 17, 5, 21, -3, -4, 8, 24, -1, 7, -12, 29, 13, 28, 13, 16, 27, -4, 20, 19, -3, 26, 13, 5, 10, 4, 17, 0, 4, 15, 33, 11, 13, 28, -1, -11, 7, 32, 5, 20, 10, 25, -4, -5, 20, 34, 15, 29, 24, 4, 34, 28, 15, 24, 29, 0]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(_sum(*inp), exp, 0)
