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


inputs = [[(10, 8, 5, 2, 10, 15, 10, 8, 5, 8, 8, 2), 4], [(10, 8, 5, 2, 10, 15, 10, 8, 5, 8, 8, 2), 10], [(10, 8, 5, 2, 10, 15, 10, 8, 5, 8, 8, 2), 8], [(5, 10, 15, 20, 25, 30), 15], [(1.5, 2.3, 4.7, 1.5, 7.8, 9.1, 1.5), 1.5], [('apple', 'banana', 'cherry', 'apple', 'banana', 'apple'), 'apple'], [('apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 3.14), 'apple'], [(), 10], [(), 'apple'], [(), ''], [(['apple', 'banana'], ['cherry', 'apple', 'banana'], ['apple', 'cherry']), 'apple'], [(), 5], [([1, 2, 3], [4, 5, 6], [7, 8, 9, 10]), [1, 2, 3]], [(1, 'hello', True, 5.5, [1, 2, 3], [4, 5, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False), 'hello'], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True), 'apple'], [(), []], [(['cherry', 'apple', 'banana'], ['apple', 'cherry']), 'apple'], [(1, True, 5.5, [1, 2, 3], [4, 5, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False), 'hello'], [(5, 10, 15, 25, 30), 7], [(1, 2, 3), [1, 5, 2, 3]], [(7, 10, 15, 20, 25, 30), 15], [(1, 2, 3), [1, 5, 2, 3, 2]], [(5, 10, 15, 20, 25, 30), 16], [(24, 1, 2, 25, 3), [1, 5, 2, 5, 3, 2]], [(0, 24, 1, 2, 3), [1, 5, 2, 5, 3, 2]], [(5, 10, 15, 20, 25, 30), [5, 10, 15, 20, 25, 30]], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True), [10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True]], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True), [10, 15, 9, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True]], [([1, 2, 3], [4, 5, 6]), [[1, 2, 3], [4, 5, 6], [7, 8, 9, 20]]], [(1, 5, 2, 5, 3, 2), [1, 5, 2, 5, 3, 2]], [('banana',), 10], [(5, 10, 15, 20, 25, 30), 25], [(), 'aepple'], [(1, 5, 2, 3), [1, 5, 2, 3]], [(0, 24, 1, 2, 3), [0, 24, 1, 2, 3]], [(5, 6, 10, 15, 20, 25, 30), 16], [(1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False), [[4, 6], 1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False]], [(None, 74, None, 5.5, False, 'cherry', 9.1, -51, True), []], [(1, 5, 2, 5, 3, 2), [1, 5, 2, 5, 3, 2, 2]], [('apple', 'a', 'JMv', 'MzMX'), 5], [('baJMva', 'banana', 'banana'), 10], [(None, 74, None, 5.5, False, 'cherry', 9.1, -51, True), [True, False, False, False]], [(1, 'hello', True, 5.5, [1, 2, 3], [4, 5, 6], {'a': 1, 'b': 3}, True, 'hello', 'hello', False), 'hello'], [(False, True, True), []], [(56.56098853425999, 69, 8), []], [('banana',), ['banana']], [('apple', 'a', 'JJMv', 'MzMX', 'apple'), ['apple', 'a', 'JMv', 'MzMX', 'apple']], [('apple', 'banana', 'chrerry', 'apple', 'banana', 'apple'), 'apple'], [(7.20597881844995, 5.5, 5.5, 12.262087321967073, 2.3, -43.60056353102604), []], [(False, False, True, False, True, False, True, False), 'aepple'], [(1, 5, 3), [1, 5, 2, 3]], [(), -51], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True, True), [10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True]], [(['cherry', 'apple', 'banana'], ['apple', 'cherry']), [['cherry', 'apple', 'banana'], ['apple', 'cherry']]], [('apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 6, 3.14), 'apple'], [('a', 'MzMX', 'apple'), ['apple', 'a', 'JMv', 'MzMX', 'apple', 'apple']], [([1, 2, 3], [4, 5, 6], [4, 5, 6]), [[1, 2, 3], [4, 5, 6]]], [(1, 5, 2, 6, 5, 3, 2), [1, 5, 2, 5, 3, 2]], [('apple', 7, 3.14, 1, 'apple', 'banana', 6, 3.14), 'cherry'], [('apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 3.14, 'apple'), 'cherry'], [(1, 2, 5, 3), [1, 5, 2, 3]], [(1.5, 2.3, 4.7, 1.019517386952951, 7.8, 9.1, 1.5), 1.5], [(1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False), [[4, 6], 1, True, 5.5, [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False]], [([1, 2, 3], [4, 5, 6], [7, 8, 9, 10], [4, 5, 6]), [[1, 2, 3], [4, 5, 6], [7, 8, 9, 10]]], [('bananaapple', 'a', 'JJMv', 'MzMX', 'apple'), ['apple', 'a', 'JJMv', 'MzMX', 'apple']], [('apple', 'a', 'MzMX', 'a'), 5], [(False, False, True, True, False), []], [('a', 'MzMX', 'aaepplepple'), ['a', 'MzMX', 'apple']], [('apple', 'banana', 'chrerrhelloy', 'chrerry', 'banana', 'baanana', 'apple'), ['apple', 'banana', 'chrerry', 'banana', 'apple']], [(1, 2, 3, 2), [1, 5, 2, 3, 2]], [('MzMX', 'aaepplepple'), ['a', 'MzMX', 'a', 'apple']], [(30, 0, 24, 1, 2, 3, 0, 2), [30, 0, 24, 1, 2, 3, 0]], [('baJMva', 'banana', 'banana'), 1], [('apple', 'a', 'JJMv', 'aaaepplepple', 'MzMX', 'apple', 'apple'), ['apple', 'a', 'JJMv', 'MzMX', 'apple', 'apple']], [('MzMX', 'aaepplepple'), ['a', 'MzMX', 'apple']], [(5, 6, 10, 15, 25, 30), 17], [(30, 0, 24, 1, 2, 3, 25, 0, 2), [30, 0, 24, 1, 2, 3, 25, 0, 2]], [(2.3, 7.20597881844995, 5.5, 5.5, 12.262087321967073, 2.3, -43.60056353102604, 12.262087321967073), [2.3, 7.20597881844995, 5.5, 5.5, 12.262087321967073, 2.3, -43.60056353102604]], [(), [['apple', 'cherry']]], [(24, 1, 2, 25, 3), [24, 1, 2, 24, 3]], [(1, 2, 3, 3, 2, 3), [1, 5, 2, 3, 2]], [('apple', 3.14, 'banana', 1, 'apple', 'banana', 6, 3.14), ['apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 6, 3.14]], [(0, 24, 1, 2, 3, 24), [3, 0, 24, 1, 2, 3]], [(56.56098853425999, 69, 8), [74, 20, False, -89]], [(1, 5, 2, 2, 5), [1, 2, 3]], [(1, 2, 5, 3, 2), [1, 5, 2, 3]], [(30, 0, 24, 1, 2, 3, 25, 0, 2), [30, 0, 1, 2, 3, 25, 0, 2]], [(1, 2, 7), [1, 2, 2]], [(1, 6, 2, 3), [1, 2, 4, 5, 3]], [(1, 2, 3), [1, 2, 3, 2]], [(5, 6, 10, 15, 20, 25, 31, 30), 6], [(False, False, True, False, True, False, False, True, False), [False, False, True, False, True, False, False, True, False]], [(24, 1, 2, 26, 3), [24, 1, 2, 26, 3, 26]], [('apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 'appple', 3.14, 'apple'), ['apple', 1, 3.14, 'banana', 1, 'apple', 3.14, 'apple']], [(1, 5, 2, 3), [3, 1, 5, 2, 3]], [(30, 0, 24, 1, 2, 4, 0), [30, 24, 1, 2, 3, 0]], [(30, 0, 24, 1, 2, 3, 0, 2), [30, 0, 24, 1, 2, 2, 3, 0, 2]], [(10, 15, 20, 'apple', 'banana', 'apple', True, False, True, True, 'apple'), [10, 15, 9, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True]], [(5, 6, 10, 15, 20, 25, 31, 30), -51], [(30, 0, 24, 1, 2, 3, 0, 2), [30, 0, 24, 1, 2, 3, 0, 2]], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True), [10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True]], [('apple', 'banana', 'chrerry', 'apple', 'banana', 'apple'), 'applehello'], [(1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', False), [1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False]], [(7, 10, 15, 20, 25), 9], [(0, 24, 1, 2, 3, 0, 2), [30, 0, 24, 1, 2, 3, 0]], [(1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', False, 'hello'), [1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False]], [(10, 15, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True, True, 'apple'), [10, 15, 9, 20, 'apple', 'banana', 'apple', 'cherry', True, False, True]], [([1, 2, 3], [4, 6], [7, 8, 9, 10], [4, 5, 6]), [[1, 2, 3], [4, 6, 5, 6], [7, 8, 9, 10]]], [(24, 1, 2, 26, 3, 26), [24, 1, 2, 26, 3, 26]], [('apple', 'banana', 1, 'apple', 'banana', 6, 3.14), ['apple', 1, 3.14, 'banana', 1, 'apple', 'banana', 6, 3.14]], [(1, 2, 3, 2), [1, 2, 3, 2]], [([1, 2, 3], [1, 2, 3], [4, 5, 6, 4], [4, 5, 7], [7, 8, 9, 10], [4, 5, 6]), [[1, 2, 3], [4, 5, 6, 4], [4, 5, 7], [7, 8, 9, 10], [4, 5, 6]]], [('apple', 'a', 'JMv', 'MzMX'), False], [(1, True, 5.5, [1, 16, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', False), [1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False, 1]], [(1, True, 5.5, [1, 2, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', 'hello', False, 25), [1, True, 5.5, [1, 0, 16, 3], [4, 6], {'a': 1, 'b': 2}, True, 'hello', False]]]
results = [0, 3, 4, 1, 3, 3, 2, 0, 0, 0, 0, 0, 1, 3, 2, 0, 0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(count_X(*inp), exp, 0)
