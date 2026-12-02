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


inputs = [[2, 3, 7], [4, 2, 7], [1, 13, 17], [100, 50, 4000], [25, 10, 500], [7, 11, 123], [25, 123, 500], [100, 4000, 4000], [4000, 4000, 4000], [4000, 50, 4000], [25, 123, 7], [500, 50, 4000], [50, 500, 50], [6, 122, 7], [7, 123, 7], [100, 4000, 50], [500, 50, 500], [4000, 50, 50], [6, 122, 122], [7, 123, 123], [50, 123, 7], [122, 7, 122], [122, 7, 11], [123, 25, 50], [4001, 50, 50], [4000, 50, 501], [122, 101, 100], [25, 10, 10], [25, 10, 501], [500, 6, 123], [7, 123, 500], [501, 123, 7], [50, 124, 7], [100, 122, 100], [123, 26, 25], [50, 50, 50], [4001, 26, 25], [499, 50, 4000], [4000, 50, 499], [103, 102, 102], [123, 7, 123], [50, 3999, 4000], [500, 50, 6], [4000, 499, 4000], [101, 103, 4001], [25, 500, 123], [25, 26, 123], [499, 4000, 499], [4000, 11, 4000], [25, 50, 4000], [49, 7, 7], [7, 7, 123], [499, 4000, 4000], [6, 500, 50], [500, 50, 501], [500, 51, 500], [4001, 4001, 499], [4001, 4001, 4001], [499, 4000, 6], [500, 51, 6], [100, 500, 500], [4000, 7, 124], [25, 500, 25], [4000, 49, 50], [499, 499, 4000], [50, 123, 123], [6, 4000, 50], [100, 103, 4001], [50, 121, 122], [501, 8, 7], [25, 499, 25], [10, 10, 500], [4000, 4001, 4000], [4000, 3999, 499], [101, 101, 4001], [500, 50, 7], [3999, 123, 7], [25, 25, 10], [11, 123, 11], [101, 101, 6], [50, 4000, 4000], [100, 51, 4000], [10, 500, 10], [101, 25, 50], [501, 7, 7], [50, 4000, 3999], [10, 500, 25], [25, 499, 123], [501, 49, 6], [102, 102, 102], [121, 4000, 51], [502, 123, 7], [50, 3998, 501], [25, 121, 121], [25, 9, 9], [501, 7, 502], [11, 25, 11], [3999, 101, 500], [7, 12, 500], [7, 122, 7], [499, 6, 499], [25, 11, 25], [499, 11, 4000], [121, 4000, 121], [50, 102, 50], [7, 8, 123]]
results = [(2, 1), None, (4, 1), (0, 80), (0, 50), (5, 8), (20, 0), (0, 1), (0, 1), (0, 80), None, (0, 80), (1, 0), None, (1, 0), None, (0, 10), (0, 1), (0, 1), (0, 1), None, (1, 0), None, (0, 2), (0, 1), None, None, (0, 1), None, None, None, None, None, (1, 0), None, (0, 1), None, (0, 80), None, (0, 1), (1, 0), (80, 0), None, (1, 0), (8, 31), None, None, (1, 0), (1, 0), (0, 80), (0, 1), None, (0, 1), None, None, (1, 0), None, (0, 1), None, None, (0, 1), None, (1, 0), None, None, (0, 1), None, None, None, None, (1, 0), (0, 50), (1, 0), None, None, None, None, None, (1, 0), None, (0, 1), (40, 0), (1, 0), (0, 2), (0, 1), None, None, None, None, (0, 1), None, None, None, (0, 1), (0, 1), None, (1, 0), None, (8, 37), (1, 0), (1, 0), (1, 0), None, (1, 0), (1, 0), (5, 11)]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_solution(*inp), exp, 0)
