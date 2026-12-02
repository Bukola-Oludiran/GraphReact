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


inputs = [[[2, 5, 5, 5, 6, 6, 8, 9, 9, 9], 5], [[2, 3, 5, 5, 6, 6, 8, 9, 9, 9], 5], [[1, 2, 4, 5, 6, 6, 8, 9, 9, 9], 6], [[5], 5], [[5, 5, 5, 5, 5], 5], [[5, 5], 5], [[5, 5, 5], 5], [[5, 5, 5, 5], 5], [[5, 5, 5, 5, 5, 5], 5], [[5, 5, 5, 5, 6], 5], [[5, 5, 5, 6], 5], [[5, 5, 5, 6], 6], [[5, 5, 5, 5, 6], 6], [[5, 5, 5, 6, 6], 5], [[5, 5, 6], 6], [[5, 5, 6], 5], [[4, 5, 5, 5, 6], 6], [[4, 5], 5], [[5, 6], 5], [[5, 6], 6], [[5, 5, 5, 5, 5, 5, 5], 5], [[5, 5, 5, 6, 6, 6], 5], [[5, 6, 6], 5], [[4, 4, 5, 5], 5], [[4, 4, 5, 5], 4], [[5, 5, 5, 6, 6], 6], [[5, 5, 6, 6, 6], 5], [[4, 4, 5], 5], [[5, 5, 5, 5, 5, 5, 5, 5], 5], [[4, 5, 5, 5, 6], 5], [[4, 4, 4, 5], 5], [[4, 4, 5], 4], [[5, 5, 5, 6, 6, 6, 6], 5], [[4, 5, 5, 6, 6, 6], 5], [[4], 4], [[4, 5], 4], [[5, 5, 5, 5, 5, 5, 5, 5, 5], 5], [[5, 6, 6, 6], 5], [[4, 5, 5, 5, 5, 5, 5, 5, 5], 4], [[4, 5, 5], 4], [[5, 5, 5, 5, 6, 6], 6], [[5, 5, 5, 6, 6, 6, 6], 6], [[5, 5, 5, 6, 6, 6], 6], [[4, 4, 4, 4, 5], 5], [[4, 5, 5, 6, 6, 6], 4], [[4, 4, 5, 5, 5], 4], [[5, 5, 5, 5, 6, 6, 6], 5], [[5, 5, 5, 5, 6, 6], 5], [[4, 4, 4], 4], [[4, 5, 6], 5], [[5, 6, 6, 6], 6], [[4, 5, 5, 5, 5, 6], 5], [[5, 5, 6, 6, 6], 6], [[4, 5, 6, 6, 6, 6], 5], [[4, 6, 6, 6], 6], [[4, 4, 5, 5, 5, 5], 4], [[5, 6, 6, 6, 6], 5], [[5, 5, 6, 6, 6, 6], 6], [[4, 4], 4], [[4, 6, 6, 6], 4], [[4, 6, 6, 6, 6], 4], [[4, 5, 5, 6, 6, 6, 6], 5], [[5, 6, 6, 6, 6], 6], [[5, 5, 6, 6], 6], [[5, 5, 6, 6, 6, 6], 5], [[5, 5, 5, 6, 6, 6, 6, 6, 6], 5], [[5, 6, 6, 6, 6, 6], 5], [[4, 5, 6, 6, 6], 5], [[4, 5, 5, 6, 6], 6], [[4, 5, 5, 5, 6, 6], 6], [[4, 5, 5, 6, 6, 6], 6], [[4, 6], 4], [[4, 4, 5, 5, 5, 5, 5], 4], [[4, 5, 6], 4], [[5, 6, 6, 6, 6, 6], 6], [[6], 6], [[4, 5, 5, 6, 6, 6, 6], 6], [[4, 4, 4, 4], 4], [[5, 5, 5, 5, 5, 5, 5, 5, 5, 5], 5], [[4, 5, 6, 6, 6], 4], [[4, 4, 4, 5, 5], 4], [[4, 5, 6], 6], [[4, 5, 5, 5, 5, 6], 6], [[4, 5, 5, 5, 5], 5], [[5, 5, 5, 5, 6, 6, 6, 6], 5], [[5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5], 5], [[4, 6], 6], [[4, 5, 5, 5, 5], 4], [[4, 5, 5, 5, 5, 5], 5], [[4, 5, 5, 5, 6, 6], 5], [[4, 4, 5, 5, 5, 6], 6], [[4, 4, 5, 5, 5, 5], 5], [[4, 5, 5, 5, 6, 6, 6], 5], [[4, 5, 5, 5, 5, 6], 4], [[4, 4, 4, 5], 4], [[5, 5, 5, 6, 6, 6, 6, 6, 6, 6], 5], [[4, 4, 4, 5, 5], 5], [[6, 6], 6], [[4, 5, 5, 5, 7], 5], [[4, 4, 5, 5, 5], 5], [[4, 5, 5, 5, 6], 4], [[4, 5, 6, 6, 6, 6], 4], [[5, 5, 5, 5, 5, 6, 6], 6], [[4, 5, 6, 6, 6, 6], 6], [[4, 5, 5, 6], 5]]
results = [1, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0, 3, 4, 0, 2, 0, 4, 1, 0, 1, 0, 0, 0, 2, 0, 3, 0, 2, 0, 1, 3, 0, 0, 1, 0, 0, 0, 0, 0, 0, 4, 3, 3, 4, 0, 0, 0, 0, 0, 1, 1, 1, 2, 1, 1, 0, 0, 2, 0, 0, 0, 1, 1, 2, 0, 0, 0, 1, 3, 4, 3, 0, 0, 0, 1, 0, 3, 0, 0, 0, 0, 2, 5, 1, 0, 0, 1, 0, 1, 1, 5, 2, 1, 0, 0, 0, 3, 0, 1, 2, 0, 0, 5, 2, 1]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_first_occurrence(*inp), exp, 0)
